//! Cycle-accurate 8-bit Timer/Counter0 and Timer/Counter2 (ATmega328P and ATmega2560).
//!
//! One generic [`Timer8`] state machine; [`Timer8::timer0`] and [`Timer8::timer2`] pick the
//! register set, prescaler table and OCnA/OCnB pins for a chip [`Variant`].
//!
//! Model (per timer clock, i.e. per prescaler tick):
//! - A compare match is detected when `TCNT == OCR`; the flag (OCFnx) and the OCnx pin action
//!   take effect on the next timer clock, i.e. in the transition that leaves that value
//!   (datasheet "Setting of OCFnx" diagram). So Fast PWM with OCR = N is high for N + 1 of
//!   256 clocks (OCR = 0 gives a one-clock spike, OCR = 255 is constantly high), as on silicon.
//! - TOV is set in the transition into BOTTOM (Normal/CTC/Fast: leaving MAX/TOP; phase correct:
//!   arriving at 0).
//! - OCR double buffering in Fast PWM updates when the counter wraps (BOTTOM); in phase correct
//!   at TOP. Normal and CTC write OCR immediately. Reads return the last written value.
//! - A TCNT write blocks the compare match of the next timer clock. FOCnx strobes force the
//!   compare action (non-PWM modes only) without flag or interrupt.
//! - The spans handed to `tick` are split at events, so any `cycles` value is exact; runs of
//!   uneventful counts are skipped arithmetically.
//!
//! Documented limitations:
//! - Prescaler: one free-running 10-bit counter per timer (all divisors divide 1024), reset by
//!   GTCCR.PSRSYNC. Real chips share one prescaler between Timer0 and Timer1; that coupling is
//!   not modelled. GTCCR belongs to Timer0 here (TSM is stored, otherwise ignored); GTCCR.PSRASY
//!   is not modelled for Timer2.
//! - Timer0 external clock T0 (CS = 6, 7) is treated as stopped.
//! - Timer2 asynchronous mode (ASSR.AS2) is stored but the timer always runs from the system
//!   clock; the update-busy flags never set.
//! - Reserved WGM modes 4 and 6 count like Normal mode without pin PWM behaviour.
//! - Register writes take effect before the ticks of the instruction that wrote them.
//! - Pathological phase-correct settings (TCNT or OCRA moved above TOP) follow a simplified
//!   rule: the counter turns around at once.

use super::bus::{Ctx, Peripheral, PinBus};
use super::irq::IrqController;
use super::{regmap_atmega2560 as m2560, regmap_atmega328p as m328};
use std::ops::RangeInclusive;

/// Which chip's vectors and pin numbers to use (register addresses are identical).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Variant {
    Atmega328p,
    Atmega2560,
}

#[derive(Clone)]
struct Layout {
    tccra: u16,
    tccrb: u16,
    tcnt: u16,
    ocra: u16,
    ocrb: u16,
    timsk: u16,
    tifr: u16,
    /// ASSR (Timer2 only).
    assr: Option<u16>,
    /// GTCCR (owned by Timer0 only).
    gtccr: Option<u16>,
    vec_compa: u8,
    vec_compb: u8,
    vec_ovf: u8,
    pin_a: u8,
    pin_b: u8,
    /// Divisor per CS value; 0 = stopped.
    divisors: [u16; 8],
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Normal,
    Ctc,
    Fast,
    Phase,
}

const TOV: u8 = 1;
const OCFA: u8 = 2;
const OCFB: u8 = 4;

/// An 8-bit timer. Build with [`Timer8::timer0`] or [`Timer8::timer2`].
pub struct Timer8 {
    l: Layout,
    addrs: Vec<RangeInclusive<u16>>,
    tccra: u8,
    tccrb: u8,
    tcnt: u8,
    /// OCR write buffers (what the CPU reads back).
    buf: [u8; 2],
    /// OCR values used by the compare unit.
    ocr: [u8; 2],
    timsk: u8,
    tifr: u8,
    psc: u16,
    up: bool,
    block_cmp: bool,
    /// OCnx output latches.
    oc: [bool; 2],
    gtccr: u8,
}

impl Timer8 {
    pub fn timer0(variant: Variant) -> Self {
        let (ovf, ca, cb, pa, pb) = match variant {
            Variant::Atmega328p => (
                m328::VEC_TIMER0_OVF,
                m328::VEC_TIMER0_COMPA,
                m328::VEC_TIMER0_COMPB,
                6,
                5,
            ),
            Variant::Atmega2560 => (
                m2560::VEC_TIMER0_OVF,
                m2560::VEC_TIMER0_COMPA,
                m2560::VEC_TIMER0_COMPB,
                13,
                4,
            ),
        };
        Self::new(Layout {
            tccra: m328::TCCR0A,
            tccrb: m328::TCCR0B,
            tcnt: m328::TCNT0,
            ocra: m328::OCR0A,
            ocrb: m328::OCR0B,
            timsk: m328::TIMSK0,
            tifr: m328::TIFR0,
            assr: None,
            gtccr: Some(m328::GTCCR),
            vec_compa: ca,
            vec_compb: cb,
            vec_ovf: ovf,
            pin_a: pa,
            pin_b: pb,
            divisors: [0, 1, 8, 64, 256, 1024, 0, 0],
        })
    }

    pub fn timer2(variant: Variant) -> Self {
        let (ovf, ca, cb, pa, pb) = match variant {
            Variant::Atmega328p => (
                m328::VEC_TIMER2_OVF,
                m328::VEC_TIMER2_COMPA,
                m328::VEC_TIMER2_COMPB,
                11,
                3,
            ),
            Variant::Atmega2560 => (
                m2560::VEC_TIMER2_OVF,
                m2560::VEC_TIMER2_COMPA,
                m2560::VEC_TIMER2_COMPB,
                10,
                9,
            ),
        };
        Self::new(Layout {
            tccra: m328::TCCR2A,
            tccrb: m328::TCCR2B,
            tcnt: m328::TCNT2,
            ocra: m328::OCR2A,
            ocrb: m328::OCR2B,
            timsk: m328::TIMSK2,
            tifr: m328::TIFR2,
            assr: Some(m328::ASSR),
            gtccr: None,
            vec_compa: ca,
            vec_compb: cb,
            vec_ovf: ovf,
            pin_a: pa,
            pin_b: pb,
            divisors: [0, 1, 8, 32, 64, 128, 256, 1024],
        })
    }

    fn new(l: Layout) -> Self {
        let mut addrs = vec![l.tccra..=l.ocrb, l.timsk..=l.timsk, l.tifr..=l.tifr];
        for a in [l.assr, l.gtccr].into_iter().flatten() {
            addrs.push(a..=a);
        }
        Timer8 {
            l,
            addrs,
            tccra: 0,
            tccrb: 0,
            tcnt: 0,
            buf: [0; 2],
            ocr: [0; 2],
            timsk: 0,
            tifr: 0,
            psc: 0,
            up: true,
            block_cmp: false,
            oc: [false; 2],
            gtccr: 0,
        }
    }

    fn wgm(&self) -> u8 {
        (self.tccra & 3) | (((self.tccrb >> 3) & 1) << 2)
    }
    fn mode(&self) -> Mode {
        match self.wgm() {
            2 => Mode::Ctc,
            3 | 7 => Mode::Fast,
            1 | 5 => Mode::Phase,
            _ => Mode::Normal,
        }
    }
    fn pwm(&self) -> bool {
        matches!(self.mode(), Mode::Fast | Mode::Phase)
    }
    fn top(&self) -> u8 {
        match self.mode() {
            Mode::Ctc => self.ocr[0],
            Mode::Fast | Mode::Phase if self.wgm() & 4 != 0 => self.ocr[0],
            _ => 0xFF,
        }
    }
    fn com(&self, ch: usize) -> u8 {
        (self.tccra >> (6 - 2 * ch)) & 3
    }
    fn divisor(&self) -> u16 {
        self.l.divisors[(self.tccrb & 7) as usize]
    }
    /// Is the OCn pin connected for this channel under the current mode?
    fn connected(&self, ch: usize) -> bool {
        match self.com(ch) {
            0 => false,
            1 => match self.mode() {
                Mode::Normal | Mode::Ctc => true,
                // Toggle only for OCnA with WGMn2 set; reserved for channel B.
                Mode::Fast | Mode::Phase => ch == 0 && self.wgm() & 4 != 0,
            },
            _ => true,
        }
    }

    fn apply_pins(&self, ctx: &mut Ctx) {
        for (ch, pin) in [self.l.pin_a, self.l.pin_b].into_iter().enumerate() {
            let level = self.connected(ch).then_some(self.oc[ch]);
            ctx.pins.set_override(pin, level);
        }
    }

    fn sync_irq(&self, ctx: &mut Ctx) {
        for (bit, vec) in [
            (TOV, self.l.vec_ovf),
            (OCFA, self.l.vec_compa),
            (OCFB, self.l.vec_compb),
        ] {
            if self.tifr & self.timsk & bit != 0 {
                ctx.irq.raise(vec);
            } else {
                ctx.irq.clear(vec);
            }
        }
    }

    /// Compare-match pin action; `up` is the counting direction (phase correct).
    fn match_action(&mut self, ch: usize, up: bool) {
        if !self.connected(ch) {
            return;
        }
        let com = self.com(ch);
        self.oc[ch] = match (self.mode(), com) {
            (_, 1) => !self.oc[ch],
            (Mode::Phase, 2) => !up,
            (Mode::Phase, _) => up,
            (_, 2) => false,
            _ => true,
        };
    }

    /// Fast PWM: BOTTOM action (set for non-inverting, clear for inverting).
    fn bottom_action(&mut self, ch: usize) {
        if !self.connected(ch) {
            return;
        }
        match self.com(ch) {
            2 => self.oc[ch] = true,
            3 => self.oc[ch] = false,
            _ => {}
        }
    }

    /// Advance the counter by exactly one timer clock. Returns true if an OC latch changed.
    fn step_one(&mut self) -> bool {
        let old = self.tcnt;
        let top = self.top();
        let cmp_ok = !self.block_cmp;
        self.block_cmp = false;
        let oc_before = self.oc;
        let tov;
        let mut update_ocr = false;
        let mut wrap = false;
        let new = match self.mode() {
            Mode::Normal => {
                tov = old == 0xFF;
                old.wrapping_add(1)
            }
            Mode::Ctc => {
                tov = old == 0xFF;
                if old == top || old == 0xFF {
                    0
                } else {
                    old + 1
                }
            }
            Mode::Fast => {
                wrap = old == top || old == 0xFF;
                tov = wrap;
                update_ocr = wrap;
                if wrap {
                    0
                } else {
                    old + 1
                }
            }
            Mode::Phase => {
                let n = if self.up {
                    if old >= top {
                        self.up = false;
                        update_ocr = true;
                        old.saturating_sub(1)
                    } else {
                        old + 1
                    }
                } else if old == 0 {
                    self.up = true;
                    top.min(1)
                } else {
                    old - 1
                };
                tov = n == 0;
                n
            }
        };
        if cmp_ok {
            for ch in 0..2 {
                if old == self.ocr[ch] {
                    self.tifr |= if ch == 0 { OCFA } else { OCFB };
                    self.match_action(ch, self.up);
                }
            }
        }
        if wrap {
            self.bottom_action(0);
            self.bottom_action(1);
        }
        if tov {
            self.tifr |= TOV;
        }
        if update_ocr {
            self.ocr = self.buf;
        }
        self.tcnt = new;
        self.oc != oc_before
    }

    /// Number of timer clocks that only move TCNT by one with no flag, pin or buffer effect.
    fn skippable(&self) -> u64 {
        if self.block_cmp {
            return 0;
        }
        let t = self.tcnt;
        let top = self.top();
        if self.mode() != Mode::Phase || self.up {
            if self.mode() == Mode::Phase && t >= top {
                return 0;
            }
            let mut best = 0xFFu8;
            for c in [self.ocr[0], self.ocr[1], top] {
                if c >= t && c < best {
                    best = c;
                }
            }
            (best - t) as u64
        } else {
            // Counting down: stop before the move 1 -> 0 (sets TOV) and before matches.
            let mut best = 1u8;
            for c in [self.ocr[0], self.ocr[1]] {
                if c <= t && c > best {
                    best = c;
                }
            }
            t.saturating_sub(best) as u64
        }
    }

    fn advance(&mut self, mut n: u64, ctx: &mut Ctx) {
        let mut touched = false;
        while n > 0 {
            let m = self.skippable().min(n);
            if m > 0 {
                if self.mode() == Mode::Phase && !self.up {
                    self.tcnt -= m as u8;
                } else {
                    self.tcnt += m as u8;
                }
                n -= m;
                continue;
            }
            if self.step_one() {
                self.apply_pins(ctx);
            }
            touched = true;
            n -= 1;
        }
        if touched {
            self.sync_irq(ctx);
        }
    }

    /// Force output compare (FOCnx): non-PWM modes only; no flag, no interrupt.
    fn force(&mut self, ch: usize) {
        if !self.pwm() {
            self.match_action(ch, true);
        }
    }

    fn set_ocr(&mut self, ch: usize, v: u8) {
        self.buf[ch] = v;
        if !self.pwm() {
            self.ocr[ch] = v;
        }
    }
}

impl Peripheral for Timer8 {
    fn addresses(&self) -> &[RangeInclusive<u16>] {
        &self.addrs
    }

    fn read(&mut self, addr: u16, stored: u8, _ctx: &mut Ctx) -> u8 {
        if addr == self.l.tcnt {
            self.tcnt
        } else if addr == self.l.tifr {
            self.tifr
        } else {
            stored
        }
    }

    /// SBI/CBI on TIFRn: SBI writes 1 to that bit only (clears that flag); CBI is a no-op.
    fn write_bit(&mut self, addr: u16, bit: u8, set: bool, stored: u8, ctx: &mut Ctx) -> u8 {
        if addr == self.l.tifr {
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
        let l = self.l.clone();
        let mut ret = value;
        if addr == l.tccra {
            self.tccra = value;
            if !self.pwm() {
                self.ocr = self.buf;
            }
            self.apply_pins(ctx);
        } else if addr == l.tccrb {
            self.tccrb = value & !0xC0;
            ret = self.tccrb;
            if !self.pwm() {
                self.ocr = self.buf;
            }
            if value & 0x80 != 0 {
                self.force(0);
            }
            if value & 0x40 != 0 {
                self.force(1);
            }
            self.apply_pins(ctx);
        } else if addr == l.tcnt {
            self.tcnt = value;
            self.block_cmp = true;
        } else if addr == l.ocra {
            self.set_ocr(0, value);
        } else if addr == l.ocrb {
            self.set_ocr(1, value);
        } else if addr == l.timsk {
            self.timsk = value & 7;
            ret = self.timsk;
            self.sync_irq(ctx);
        } else if addr == l.tifr {
            self.tifr &= !(value & 7);
            ret = self.tifr;
            self.sync_irq(ctx);
        } else if Some(addr) == l.gtccr {
            if value & 1 != 0 {
                self.psc = 0;
            }
            // PSRSYNC / PSRASY clear themselves; only TSM is kept.
            self.gtccr = value & 0x80;
            ret = self.gtccr;
        }
        // ASSR is stored as plain RAM (async mode not modelled).
        ret
    }

    fn tick(&mut self, cycles: u32, ctx: &mut Ctx) {
        let total = self.psc as u64 + cycles as u64;
        let d = self.divisor() as u64;
        // `d == 0` (prescaler stopped) yields no ticks; `checked_div` is `None` exactly then.
        let ticks = total.checked_div(d).map_or(0, |q| q - self.psc as u64 / d);
        self.psc = (total % 1024) as u16;
        if ticks > 0 {
            self.advance(ticks, ctx);
        }
    }

    fn cycles_until_event(&self, _irq: &IrqController, _pins: &PinBus) -> u64 {
        let d = self.divisor() as u64;
        if d == 0 {
            return u64::MAX;
        }
        // The first `skippable()` timer clocks only move TCNT; the next one has an effect.
        // Timer clock number k completes once psc + cycles >= (psc / d + k) * d.
        let psc = self.psc as u64;
        (psc / d + self.skippable() + 1) * d - psc
    }

    fn on_irq_ack(&mut self, vector: u8, _ctx: &mut Ctx) {
        if vector == self.l.vec_ovf {
            self.tifr &= !TOV;
        } else if vector == self.l.vec_compa {
            self.tifr &= !OCFA;
        } else if vector == self.l.vec_compb {
            self.tifr &= !OCFB;
        }
    }

    fn reset(&mut self) {
        *self = Timer8::new(self.l.clone());
    }
}
