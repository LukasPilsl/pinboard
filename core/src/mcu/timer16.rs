//! 16-bit Timer/Counter with PWM: Timer1 (ATmega328P and ATmega2560) and Timer3/4/5 (2560).
//!
//! One state machine, [`Timer16`], parameterised by chip and index. It advances arithmetically
//! (never one call per cycle): a span of CPU cycles is converted to prescaler ticks and the
//! counter jumps between "interesting" values (compare values, TOP, BOTTOM, MAX), so any span
//! is exact. All 15 non-reserved WGM modes, COM output modes, FOC strobes, the shared TEMP
//! register, double-buffered OCRnx, input capture (edge select, noise canceler) and all five
//! interrupt sources are modelled.
//!
//! Timing model (one tick = one timer clock after the prescaler):
//! - A compare match is seen when the counter *leaves* the compare value, i.e. OCFnx, the OCnx
//!   pin change and the CTC clear happen one timer clock after `TCNT == OCRnx`, as in the
//!   datasheet timing diagrams. Fast PWM therefore gives a high time of `OCR + 1` clocks of
//!   `TOP + 1` (OCR = 0 is a one clock spike, OCR >= TOP is constantly high).
//! - TOVn: Normal/CTC when the counter wraps from MAX; Fast PWM when it wraps from TOP;
//!   phase correct modes when the counter reaches BOTTOM. In modes with ICRn as TOP, ICFn is
//!   set when the counter reaches TOP.
//! - OCRnx are double buffered in PWM modes (update at TOP, BOTTOM or at the wrap, per the mode
//!   table) and written directly in Normal/CTC. Reads of OCRnx return the buffered value.
//! - Phase correct output: the compare action is "clear on the way up, set on the way down"
//!   (inverted for COM = 3). The OCnx level therefore lags the comparator by one timer clock,
//!   so a pulse is symmetric around BOTTOM up to that one clock. OCR = TOP is constantly high,
//!   OCR = 0 constantly low (non-inverting).
//! - Writing TCNTn blocks the compare match on the next timer clock. Mode 13 (reserved) counts
//!   like Normal mode with the output pins disconnected.
//! - The prescaler restarts at 0 when CSn leaves 0 (the start of the instruction writing
//!   TCCRnB). External clock sources (CSn = 6 or 7, pin Tn) are treated as a stopped timer.
//! - Input capture samples ICPn once per timer clock (granularity: one tick) through
//!   `pins.read_pin`. The noise canceler needs 4 equal consecutive samples, so a capture is
//!   delayed by 4 timer clocks. Input capture is disabled while ICRn is the TOP value
//!   (WGM 8, 10, 12, 14), and ICRn is only writable in those modes. A stopped timer does not
//!   capture. ICPn is only wired to a pin where the board has one (Uno D8, Mega D49 and D48).

use super::bus::{Ctx, Peripheral, PinBus};
use super::irq::IrqController;
use super::regmap_atmega2560 as m2560;
use super::regmap_atmega328p as m328;
use std::ops::RangeInclusive;

const TOV: u8 = 1 << 0;
const ICF: u8 = 1 << 5;

/// Which chip a [`Timer16`] belongs to (register map, vectors and pins differ).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Chip {
    Atmega328p,
    Atmega2560,
}

#[derive(Debug, Clone)]
struct Config {
    index: u8,
    base: u16,
    timsk: u16,
    tifr: u16,
    channels: usize,
    vec_icf: u8,
    vec_oc: [u8; 3],
    vec_tov: u8,
    oc_pins: [Option<u8>; 3],
    icp_pin: Option<u8>,
    tccra_mask: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Normal,
    Ctc,
    Fast,
    Pc,
    Reserved,
}

#[derive(Debug, Clone, Copy)]
struct Icp {
    filtered: bool,
    cand: bool,
    count: u64,
}

#[derive(Debug, Clone)]
pub struct Timer16 {
    cfg: Config,
    addrs: [RangeInclusive<u16>; 4],
    tccra: u8,
    tccrb: u8,
    tcnt: u16,
    up: bool,
    ocr: [u16; 3],
    ocr_buf: [u16; 3],
    icr: u16,
    temp: u8,
    timsk: u8,
    tifr: u8,
    acc: u64,
    block: bool,
    oc: [bool; 3],
    applied: [Option<bool>; 3],
    icp: Option<Icp>,
}

impl Timer16 {
    /// Timer `index` of `chip`: 1 on the 328P; 1, 3, 4 or 5 on the 2560. `None` otherwise.
    pub fn new(chip: Chip, index: u8) -> Option<Timer16> {
        let cfg = match (chip, index) {
            (Chip::Atmega328p, 1) => Config {
                index,
                base: m328::TCCR1A,
                timsk: m328::TIMSK1,
                tifr: m328::TIFR1,
                channels: 2,
                vec_icf: m328::VEC_TIMER1_CAPT,
                vec_oc: [m328::VEC_TIMER1_COMPA, m328::VEC_TIMER1_COMPB, 0],
                vec_tov: m328::VEC_TIMER1_OVF,
                oc_pins: [Some(9), Some(10), None],
                icp_pin: Some(8),
                tccra_mask: 0xF3,
            },
            (Chip::Atmega2560, 1) => Self::cfg2560(
                1,
                (m2560::TCCR1A, m2560::TIMSK1, m2560::TIFR1),
                [
                    m2560::VEC_TIMER1_CAPT,
                    m2560::VEC_TIMER1_COMPA,
                    m2560::VEC_TIMER1_COMPB,
                    m2560::VEC_TIMER1_COMPC,
                    m2560::VEC_TIMER1_OVF,
                ],
                [11, 12, 13],
                None,
            ),
            (Chip::Atmega2560, 3) => Self::cfg2560(
                3,
                (m2560::TCCR3A, m2560::TIMSK3, m2560::TIFR3),
                [
                    m2560::VEC_TIMER3_CAPT,
                    m2560::VEC_TIMER3_COMPA,
                    m2560::VEC_TIMER3_COMPB,
                    m2560::VEC_TIMER3_COMPC,
                    m2560::VEC_TIMER3_OVF,
                ],
                [5, 2, 3],
                None,
            ),
            (Chip::Atmega2560, 4) => Self::cfg2560(
                4,
                (m2560::TCCR4A, m2560::TIMSK4, m2560::TIFR4),
                [
                    m2560::VEC_TIMER4_CAPT,
                    m2560::VEC_TIMER4_COMPA,
                    m2560::VEC_TIMER4_COMPB,
                    m2560::VEC_TIMER4_COMPC,
                    m2560::VEC_TIMER4_OVF,
                ],
                [6, 7, 8],
                Some(49),
            ),
            (Chip::Atmega2560, 5) => Self::cfg2560(
                5,
                (m2560::TCCR5A, m2560::TIMSK5, m2560::TIFR5),
                [
                    m2560::VEC_TIMER5_CAPT,
                    m2560::VEC_TIMER5_COMPA,
                    m2560::VEC_TIMER5_COMPB,
                    m2560::VEC_TIMER5_COMPC,
                    m2560::VEC_TIMER5_OVF,
                ],
                [46, 45, 44],
                Some(48),
            ),
            _ => return None,
        };
        let last_ocr = cfg.base + if cfg.channels == 3 { 0xD } else { 0xB };
        let addrs = [
            cfg.base..=cfg.base + 2,
            cfg.base + 4..=last_ocr,
            cfg.timsk..=cfg.timsk,
            cfg.tifr..=cfg.tifr,
        ];
        Some(Timer16 {
            cfg,
            addrs,
            tccra: 0,
            tccrb: 0,
            tcnt: 0,
            up: true,
            ocr: [0; 3],
            ocr_buf: [0; 3],
            icr: 0,
            temp: 0,
            timsk: 0,
            tifr: 0,
            acc: 0,
            block: false,
            oc: [false; 3],
            applied: [None; 3],
            icp: None,
        })
    }

    /// Every 16-bit timer of `chip` (Timer1 on the 328P; Timer1/3/4/5 on the 2560).
    pub fn all(chip: Chip) -> Vec<Timer16> {
        let idx: &[u8] = match chip {
            Chip::Atmega328p => &[1],
            Chip::Atmega2560 => &[1, 3, 4, 5],
        };
        idx.iter().filter_map(|&i| Timer16::new(chip, i)).collect()
    }

    /// Timer number (1, 3, 4 or 5).
    pub fn index(&self) -> u8 {
        self.cfg.index
    }

    fn cfg2560(
        index: u8,
        (base, timsk, tifr): (u16, u16, u16),
        v: [u8; 5],
        oc_pins: [u8; 3],
        icp_pin: Option<u8>,
    ) -> Config {
        Config {
            index,
            base,
            timsk,
            tifr,
            channels: 3,
            vec_icf: v[0],
            vec_oc: [v[1], v[2], v[3]],
            vec_tov: v[4],
            oc_pins: oc_pins.map(Some),
            icp_pin,
            tccra_mask: 0xFF,
        }
    }

    fn flag_mask(&self) -> u8 {
        TOV | 0x06 | if self.cfg.channels == 3 { 0x08 } else { 0 } | ICF
    }
    fn wgm(&self) -> u8 {
        (self.tccra & 3) | (((self.tccrb >> 3) & 3) << 2)
    }
    fn kind(wgm: u8) -> Kind {
        match wgm {
            0 => Kind::Normal,
            4 | 12 => Kind::Ctc,
            5 | 6 | 7 | 14 | 15 => Kind::Fast,
            1 | 2 | 3 | 8 | 9 | 10 | 11 => Kind::Pc,
            _ => Kind::Reserved,
        }
    }
    fn immediate(wgm: u8) -> bool {
        matches!(Self::kind(wgm), Kind::Normal | Kind::Ctc | Kind::Reserved)
    }
    fn icr_top(wgm: u8) -> bool {
        matches!(wgm, 8 | 10 | 12 | 14)
    }
    fn top(&self, wgm: u8) -> u16 {
        match wgm {
            1 | 5 => 0xFF,
            2 | 6 => 0x1FF,
            3 | 7 => 0x3FF,
            4 | 9 | 11 | 15 => self.ocr[0],
            8 | 10 | 12 | 14 => self.icr,
            _ => 0xFFFF,
        }
    }
    fn divisor(&self) -> u64 {
        match self.tccrb & 7 {
            1 => 1,
            2 => 8,
            3 => 64,
            4 => 256,
            5 => 1024,
            _ => 0, // stopped, or external clock (not modelled)
        }
    }
    fn com(&self, i: usize) -> u8 {
        (self.tccra >> (6 - 2 * i as u32)) & 3
    }
    fn connected(&self, i: usize) -> bool {
        let wgm = self.wgm();
        let com = self.com(i);
        if com == 0 || i >= self.cfg.channels {
            return false;
        }
        match Self::kind(wgm) {
            Kind::Normal | Kind::Ctc => true,
            Kind::Fast => com >= 2 || (i == 0 && wgm == 15),
            Kind::Pc => com >= 2 || (i == 0 && (wgm == 9 || wgm == 11)),
            Kind::Reserved => false,
        }
    }

    /// Apply the COM action of channel `i`; `up` is the counting direction at the match.
    fn compare_action(&mut self, i: usize, wgm: u8, up: bool) {
        let com = self.com(i);
        match Self::kind(wgm) {
            Kind::Normal | Kind::Ctc => match com {
                1 => self.oc[i] = !self.oc[i],
                2 => self.oc[i] = false,
                3 => self.oc[i] = true,
                _ => {}
            },
            Kind::Fast => match com {
                1 if i == 0 && wgm == 15 => self.oc[i] = !self.oc[i],
                2 => self.oc[i] = false,
                3 => self.oc[i] = true,
                _ => {}
            },
            Kind::Pc => match com {
                1 if i == 0 && (wgm == 9 || wgm == 11) => self.oc[i] = !self.oc[i],
                2 => self.oc[i] = !up,
                3 => self.oc[i] = up,
                _ => {}
            },
            Kind::Reserved => {}
        }
    }

    fn sync_pins(&mut self, ctx: &mut Ctx) {
        for i in 0..self.cfg.channels {
            let want = self.connected(i).then_some(self.oc[i]);
            if want != self.applied[i] {
                self.applied[i] = want;
                if let Some(pin) = self.cfg.oc_pins[i] {
                    ctx.pins.set_override(pin, want);
                }
            }
        }
    }

    fn sources(&self) -> [(u8, u8); 5] {
        let c = &self.cfg;
        [
            (TOV, c.vec_tov),
            (0x02, c.vec_oc[0]),
            (0x04, c.vec_oc[1]),
            (0x08, c.vec_oc[2]),
            (ICF, c.vec_icf),
        ]
    }

    fn update_irq(&self, ctx: &mut Ctx) {
        let mask = self.flag_mask();
        for (bit, vec) in self.sources() {
            if bit & mask == 0 {
                continue;
            }
            if self.tifr & self.timsk & bit != 0 {
                ctx.irq.raise(vec);
            } else {
                ctx.irq.clear(vec);
            }
        }
    }

    /// Number of ticks (<= `max`) that are plain counter steps without any event.
    fn plain_ticks(&self, max: u64) -> u64 {
        if self.block {
            return 0;
        }
        let wgm = self.wgm();
        let kind = Self::kind(wgm);
        let t = u32::from(self.tcnt);
        let top = u32::from(self.top(wgm));
        let ch = self.cfg.channels;
        let d = if kind == Kind::Pc && !self.up {
            let mut prev = 0u32;
            for &v in &self.ocr[..ch] {
                let v = u32::from(v);
                if v <= t && v > prev {
                    prev = v;
                }
            }
            if t >= 1 && prev < 1 {
                prev = 1;
            }
            t - prev
        } else {
            let mut next = 0xFFFFu32;
            let mut consider = |v: u32| {
                if v >= t && v < next {
                    next = v;
                }
            };
            for &v in &self.ocr[..ch] {
                consider(u32::from(v));
            }
            consider(top);
            if top >= 1 {
                consider(top - 1);
            }
            next - t
        };
        u64::from(d).min(max)
    }

    fn advance(&mut self, mut n: u64, ctx: &mut Ctx) {
        while n > 0 {
            let p = self.plain_ticks(n);
            if p > 0 {
                let down = Self::kind(self.wgm()) == Kind::Pc && !self.up;
                // `p` fits in u16: it is bounded by the distance to 0 or 0xFFFF.
                let p16 = p as u16;
                self.tcnt = if down {
                    self.tcnt.saturating_sub(p16)
                } else {
                    self.tcnt.saturating_add(p16)
                };
                n -= p;
            } else {
                self.tick1();
                self.sync_pins(ctx);
                n -= 1;
            }
        }
    }

    /// One timer clock with full semantics.
    fn tick1(&mut self) {
        let wgm = self.wgm();
        let kind = self.kind_now();
        let top = self.top(wgm);
        let old = self.tcnt;
        let up = self.up || kind != Kind::Pc;
        let blocked = std::mem::take(&mut self.block);
        let ch = self.cfg.channels;
        let mut matched = [false; 3];
        for (i, m) in matched.iter_mut().enumerate().take(ch) {
            *m = !blocked && old == self.ocr[i];
        }
        let new;
        let mut new_up = true;
        let tov;
        let bottom;
        let reached_top;
        if kind == Kind::Pc {
            if up {
                if old == top {
                    if top > 0 {
                        new = old - 1;
                        new_up = false;
                        bottom = false;
                        reached_top = false;
                    } else {
                        new = 0;
                        bottom = true;
                        reached_top = true;
                    }
                } else if old == 0xFFFF {
                    new = 0;
                    bottom = true;
                    reached_top = false;
                } else {
                    new = old + 1;
                    bottom = false;
                    reached_top = new == top;
                }
            } else if old == 0 {
                // Only after TCNT was written while the direction flag was down.
                new = u16::from(top > 0);
                bottom = false;
                reached_top = false;
            } else {
                new = old - 1;
                new_up = new == 0;
                bottom = new == 0;
                reached_top = false;
            }
            tov = bottom;
        } else {
            let wrap = old == top || old == 0xFFFF;
            new = if wrap { 0 } else { old + 1 };
            reached_top = if wrap { top == 0 } else { new == top };
            bottom = wrap;
            tov = if kind == Kind::Fast {
                wrap
            } else {
                old == 0xFFFF
            };
        }
        // Compare matches: flags and OC outputs (before the OCR update of this tick).
        for (i, &m) in matched.iter().enumerate().take(ch) {
            if m {
                self.tifr |= 1 << (i + 1);
                // At the PC turn-around the counter is going down for the output action.
                let act_up = up && !(kind == Kind::Pc && old == top);
                self.compare_action(i, wgm, act_up);
            }
        }
        if kind == Kind::Fast && bottom {
            for i in 0..ch {
                match self.com(i) {
                    2 => self.oc[i] = true,
                    3 => self.oc[i] = false,
                    _ => {}
                }
            }
        }
        if tov {
            self.tifr |= TOV;
        }
        if reached_top && Self::icr_top(wgm) {
            self.tifr |= ICF;
        }
        let update = match wgm {
            1..=3 | 10 | 11 => reached_top,
            5..=9 | 14 | 15 => bottom,
            _ => false,
        };
        if update {
            self.ocr = self.ocr_buf;
        }
        self.tcnt = new;
        self.up = new_up;
    }

    fn kind_now(&self) -> Kind {
        Self::kind(self.wgm())
    }

    fn capture(&mut self) {
        self.icr = self.tcnt;
        self.tifr |= ICF;
    }

    /// Sample ICPn for a span of `ticks` timer clocks; returns the tick (1-based) at which a
    /// capture event happens, if any.
    fn sample_icp(&mut self, ticks: u64, ctx: &mut Ctx) -> Option<u64> {
        let pin = self.cfg.icp_pin?;
        if Self::icr_top(self.wgm()) {
            self.icp = None;
            return None;
        }
        let s = ctx.pins.read_pin(pin);
        let noise = self.tccrb & 0x80 != 0;
        let rising = self.tccrb & 0x40 != 0;
        let Some(st) = self.icp.as_mut() else {
            self.icp = Some(Icp {
                filtered: s,
                cand: s,
                count: 4,
            });
            return None;
        };
        if !noise {
            let prev = st.filtered;
            st.filtered = s;
            st.cand = s;
            st.count = 4;
            return (s != prev && s == rising).then_some(1);
        }
        if s != st.cand {
            st.cand = s;
            st.count = 0;
        }
        if st.filtered == s {
            st.count = 4;
            return None;
        }
        let need = 4u64.saturating_sub(st.count).max(1);
        if need <= ticks {
            st.filtered = s;
            st.count = 4;
            (s == rising).then_some(need)
        } else {
            st.count += ticks;
            None
        }
    }

    fn write16(&self, low: u8) -> u16 {
        u16::from(self.temp) << 8 | u16::from(low)
    }
}

impl Peripheral for Timer16 {
    fn addresses(&self) -> &[RangeInclusive<u16>] {
        &self.addrs
    }

    fn read(&mut self, addr: u16, stored: u8, _ctx: &mut Ctx) -> u8 {
        if addr == self.cfg.timsk {
            return self.timsk;
        }
        if addr == self.cfg.tifr {
            return self.tifr;
        }
        match addr.wrapping_sub(self.cfg.base) {
            0 => self.tccra,
            1 => self.tccrb,
            2 => 0, // FOCnx strobes always read zero
            4 => {
                self.temp = (self.tcnt >> 8) as u8;
                self.tcnt as u8
            }
            6 => {
                self.temp = (self.icr >> 8) as u8;
                self.icr as u8
            }
            5 | 7 => self.temp,
            r @ 8..=13 => {
                let i = ((r - 8) / 2) as usize;
                if i >= self.cfg.channels {
                    return stored;
                }
                let v = self.ocr_buf[i];
                if r & 1 == 0 {
                    v as u8
                } else {
                    (v >> 8) as u8
                }
            }
            _ => stored,
        }
    }

    /// SBI/CBI on TIFRn: SBI writes 1 to that bit only (clears that flag); CBI is a no-op.
    fn write_bit(&mut self, addr: u16, bit: u8, set: bool, stored: u8, ctx: &mut Ctx) -> u8 {
        if addr == self.cfg.tifr {
            if set {
                return self.write(addr, 1 << (bit & 7), stored, ctx);
            }
            return self.tifr;
        }
        let cur = self.read(addr, stored, ctx);
        let m = 1u8 << (bit & 7);
        let v = if set { cur | m } else { cur & !m };
        self.write(addr, v, stored, ctx)
    }

    fn write(&mut self, addr: u16, value: u8, _stored: u8, ctx: &mut Ctx) -> u8 {
        if addr == self.cfg.timsk {
            self.timsk = value & self.flag_mask();
            self.update_irq(ctx);
            return self.timsk;
        }
        if addr == self.cfg.tifr {
            self.tifr &= !(value & self.flag_mask());
            self.update_irq(ctx);
            return self.tifr;
        }
        match addr.wrapping_sub(self.cfg.base) {
            0 => {
                self.tccra = value & self.cfg.tccra_mask;
                if Self::immediate(self.wgm()) {
                    self.ocr = self.ocr_buf;
                }
                self.sync_pins(ctx);
            }
            1 => {
                let old_cs = self.tccrb & 7;
                self.tccrb = value & 0xDF;
                if Self::immediate(self.wgm()) {
                    self.ocr = self.ocr_buf;
                }
                let d = self.divisor();
                if old_cs == 0 {
                    self.acc = 0;
                    self.icp = None;
                } else if d > 0 {
                    self.acc %= d;
                }
                self.sync_pins(ctx);
            }
            2 => {
                let wgm = self.wgm();
                if matches!(Self::kind(wgm), Kind::Normal | Kind::Ctc) {
                    for i in 0..self.cfg.channels {
                        if value & (0x80 >> i) != 0 {
                            self.compare_action(i, wgm, true);
                        }
                    }
                    self.sync_pins(ctx);
                }
            }
            4 => {
                self.tcnt = self.write16(value);
                self.block = true;
            }
            6 => {
                if Self::icr_top(self.wgm()) {
                    self.icr = self.write16(value);
                }
            }
            5 | 7 | 9 | 11 | 13 => self.temp = value,
            r @ (8 | 10 | 12) => {
                let i = ((r - 8) / 2) as usize;
                if i < self.cfg.channels {
                    let v = self.write16(value);
                    self.ocr_buf[i] = v;
                    if Self::immediate(self.wgm()) {
                        self.ocr[i] = v;
                    }
                }
            }
            _ => {}
        }
        value
    }

    fn tick(&mut self, cycles: u32, ctx: &mut Ctx) {
        let d = self.divisor();
        if d == 0 {
            return;
        }
        self.acc += u64::from(cycles);
        let ticks = self.acc / d;
        self.acc %= d;
        if ticks == 0 {
            return;
        }
        match self.sample_icp(ticks, ctx) {
            Some(k) if k <= ticks => {
                self.advance(k, ctx);
                self.capture();
                self.advance(ticks - k, ctx);
            }
            _ => self.advance(ticks, ctx),
        }
        self.update_irq(ctx);
    }

    fn cycles_until_event(&self, _irq: &IrqController, pins: &PinBus) -> u64 {
        let d = self.divisor();
        if d == 0 {
            return u64::MAX;
        }
        // Input capture sampling runs once per `tick` that advances the timer; it is only
        // independent of the tick granularity when the filter has settled on the pin level.
        if let Some(pin) = self.cfg.icp_pin {
            if !Self::icr_top(self.wgm()) {
                let s = pins.read_pin(pin);
                match &self.icp {
                    Some(st) if st.filtered == s && st.cand == s && st.count == 4 => {}
                    _ => return 0,
                }
            }
        }
        // `plain_ticks` timer clocks only move TCNT; the next one has an effect.
        (self.plain_ticks(u64::MAX) + 1) * d - self.acc
    }

    fn on_irq_ack(&mut self, vector: u8, _ctx: &mut Ctx) {
        let mask = self.flag_mask();
        for (bit, vec) in self.sources() {
            if bit & mask != 0 && vec == vector {
                self.tifr &= !bit;
            }
        }
    }

    fn reset(&mut self) {
        let chip = if self.cfg.channels == 2 {
            Chip::Atmega328p
        } else {
            Chip::Atmega2560
        };
        if let Some(f) = Timer16::new(chip, self.cfg.index) {
            *self = f;
        }
    }
}
