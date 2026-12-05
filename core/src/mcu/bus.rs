//! Peripheral trait, external pin state and the `IoBus` adapter used by `Mcu`.

use super::irq::IrqController;
use crate::cpu::IoBus;
use std::cell::RefCell;
use std::ops::RangeInclusive;
use std::rc::Rc;

/// State of one external pin. Pins are indexed by Arduino digital pin number
/// (Mega: analog A0..A15 = 54..69).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Pin {
    /// MCU drives the pin (DDR bit set).
    pub output: bool,
    /// Level the MCU drives when `output` (the PORTx bit).
    pub out_level: bool,
    /// Level driven by an alternate function (timer OCn, USART TX, ...). `Some` overrides
    /// `out_level` while `output` is set, as on real hardware; `None` = no override.
    pub override_level: Option<bool>,
    /// Level driven by an alternate function that owns the pin's direction as well (USART TX:
    /// the transmitter forces the pin to an output, whatever DDR says). `Some` makes the pin
    /// driven even with DDR clear and beats `override_level` and `out_level`.
    pub alt_drive: Option<bool>,
    /// Internal pull-up enabled (input mode, PORT bit set).
    pub pullup: bool,
    /// Digital level applied from outside; `None` = floating.
    pub external: Option<bool>,
    /// Analog voltage applied from outside (volts), read by the ADC.
    pub analog: f32,
}

/// An MCU-driven output change, for the GUI. `driven` is `Some(level)` while the pin is an
/// output and `None` when it becomes an input (high impedance).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PinEvent {
    pub pin: u8,
    pub driven: Option<bool>,
}

/// Per-pin timing of the driven level, for duty measurement (see `PinBus::take_duty`).
#[derive(Debug, Clone, Copy, Default)]
struct PinTiming {
    /// Cycles the pin was driven high in the current window, up to `since`.
    high: u64,
    /// Cycle stamp of the last driven-state change (or window start).
    since: u64,
    /// Driven state as of `since`.
    state: Option<bool>,
    /// Driven-state changes in the current window.
    edges: u32,
}

/// One logged MCU-side pin change for trace acquisition: the bus clock (`PinBus::now`) at the
/// change and the pin's full state right after it (see `PinBus::set_edge_log`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PinEdge {
    pub at: u64,
    pub pin: u8,
    pub state: Pin,
}

#[derive(Debug, Clone, Default)]
pub struct PinBus {
    pins: Vec<Pin>,
    events: Vec<PinEvent>,
    /// `Some` while edge logging is on (the oscilloscope): every drive-state change, with its time.
    edge_log: Option<Vec<PinEdge>>,
    version: u64,
    /// CPU cycles handed to the peripherals so far (advanced by the MCU).
    now: u64,
    window_start: u64,
    timing: Vec<PinTiming>,
}

impl PinBus {
    pub fn new(count: usize) -> Self {
        PinBus {
            pins: vec![Pin::default(); count],
            events: Vec::new(),
            edge_log: None,
            version: 0,
            now: 0,
            window_start: 0,
            timing: vec![PinTiming::default(); count],
        }
    }
    /// MCU side: `cycles` more CPU cycles elapsed (called before the peripherals tick, so an
    /// edge they produce is stamped at the end of the lump).
    pub fn advance(&mut self, cycles: u64) {
        self.now += cycles;
    }
    fn note_change(&mut self, pin: u8, after: Option<bool>) {
        self.note_change_at(pin, after, self.now);
    }
    /// `note_change` for a change that happened at bus clock `at` (not before the pin's last one).
    fn note_change_at(&mut self, pin: u8, after: Option<bool>, at: u64) {
        if let Some(t) = self.timing.get_mut(pin as usize) {
            let now = at.max(t.since);
            if t.state == Some(true) {
                t.high += now - t.since;
            }
            t.since = now;
            t.state = after;
            t.edges += 1;
        }
    }
    /// Close the measurement window: returns its length in cycles and per pin the cycles driven
    /// high and the number of driven-state changes, then starts a new window. Pins currently
    /// driven keep their level across windows. Used to derive PWM duty.
    pub fn take_duty(&mut self) -> (u64, Vec<(u64, u32)>) {
        let now = self.now;
        let total = now - self.window_start;
        self.window_start = now;
        let out = self
            .timing
            .iter_mut()
            .map(|t| {
                if t.state == Some(true) {
                    t.high += now - t.since;
                }
                t.since = now;
                let r = (t.high, t.edges);
                t.high = 0;
                t.edges = 0;
                r
            })
            .collect();
        (total, out)
    }
    /// CPU cycles handed to the peripherals so far: the bus clock edges are stamped with.
    pub fn now(&self) -> u64 {
        self.now
    }
    /// A bus holding exactly `pins` (clock 0); used to solve a circuit for a past pin state.
    pub fn from_pins(pins: Vec<Pin>) -> Self {
        let n = pins.len();
        PinBus {
            pins,
            timing: vec![PinTiming::default(); n],
            ..PinBus::default()
        }
    }
    /// Copy of every pin's state.
    pub fn pins_snapshot(&self) -> Vec<Pin> {
        self.pins.clone()
    }
    /// Switch edge logging on or off (off drops the log). Costs one `Option` check per pin
    /// change while off.
    pub fn set_edge_log(&mut self, on: bool) {
        self.edge_log = on.then(Vec::new);
    }
    /// True while edge logging is on.
    pub fn edge_log_enabled(&self) -> bool {
        self.edge_log.is_some()
    }
    /// Take the pin changes logged since the last call (empty while logging is off).
    pub fn take_edges(&mut self) -> Vec<PinEdge> {
        self.edge_log
            .as_mut()
            .map(std::mem::take)
            .unwrap_or_default()
    }
    fn log_edge(&mut self, pin: u8) {
        self.log_edge_at(pin, self.now);
    }
    /// Log a change that happened at bus clock `at <= now`, keeping the log ordered by time.
    fn log_edge_at(&mut self, pin: u8, at: u64) {
        if let Some(log) = &mut self.edge_log {
            if let Some(&state) = self.pins.get(pin as usize) {
                log.push(PinEdge { at, pin, state });
                let mut i = log.len() - 1;
                while i > 0 && log[i - 1].at > at {
                    log.swap(i - 1, i);
                    i -= 1;
                }
            }
        }
    }
    /// Counter bumped on every mutation of pin state; lets peripherals skip idle work.
    pub fn version(&self) -> u64 {
        self.version
    }
    pub fn len(&self) -> usize {
        self.pins.len()
    }
    pub fn is_empty(&self) -> bool {
        self.pins.is_empty()
    }
    pub fn pin(&self, pin: u8) -> Option<&Pin> {
        self.pins.get(pin as usize)
    }
    /// Effective driven state: an active alternate-function override beats the PORT level,
    /// but only while the pin is an output (DDR set).
    fn driven(p: &Pin) -> Option<bool> {
        p.alt_drive
            .or_else(|| p.output.then(|| p.override_level.unwrap_or(p.out_level)))
    }
    /// Level the MCU drives onto `pin` right now, `None` while it is an input (high impedance).
    pub fn driven_level(&self, pin: u8) -> Option<bool> {
        self.pins.get(pin as usize).and_then(Self::driven)
    }
    /// Peripheral side: set direction, driven level and pull-up. Logs an event if the
    /// driven state changed. Out-of-range pins are ignored.
    pub fn set_mcu(&mut self, pin: u8, output: bool, out_level: bool, pullup: bool) {
        let Some(p) = self.pins.get_mut(pin as usize) else {
            return;
        };
        let before = Self::driven(p);
        let changed = p.output != output || p.out_level != out_level || p.pullup != pullup;
        self.version += changed as u64;
        p.output = output;
        p.out_level = out_level;
        p.pullup = pullup;
        let after = Self::driven(p);
        if before != after {
            self.events.push(PinEvent { pin, driven: after });
            self.note_change(pin, after);
        }
        if changed {
            self.log_edge(pin);
        }
    }
    /// Peripheral side: an alternate function takes over the pin's output with `Some(level)`,
    /// or releases it with `None` (the PORT level applies again). Only effective while the
    /// pin's DDR output flag is set. Logs an event if the driven state changed.
    /// Out-of-range pins are ignored.
    pub fn set_override(&mut self, pin: u8, level: Option<bool>) {
        let Some(p) = self.pins.get_mut(pin as usize) else {
            return;
        };
        let before = Self::driven(p);
        let changed = p.override_level != level;
        self.version += changed as u64;
        p.override_level = level;
        let after = Self::driven(p);
        if before != after {
            self.events.push(PinEvent { pin, driven: after });
            self.note_change(pin, after);
        }
        if changed {
            self.log_edge(pin);
        }
    }
    /// Peripheral side: an alternate function that also forces the pin to an output (USART TX)
    /// drives `Some(level)`, or releases the pin with `None` (DDR and PORT apply again). The
    /// change happened `back` bus-clock cycles before now (a peripheral ticked in a lump knows
    /// the exact offset of its edge); it is stamped there in the edge log and the duty timing.
    /// Out-of-range pins are ignored.
    pub fn set_alt_drive(&mut self, pin: u8, level: Option<bool>, back: u64) {
        let Some(p) = self.pins.get_mut(pin as usize) else {
            return;
        };
        let before = Self::driven(p);
        let changed = p.alt_drive != level;
        self.version += changed as u64;
        p.alt_drive = level;
        let after = Self::driven(p);
        let at = self.now.saturating_sub(back);
        if before != after {
            self.events.push(PinEvent { pin, driven: after });
            self.note_change_at(pin, after, at);
        }
        if changed {
            self.log_edge_at(pin, at);
        }
    }
    /// Outside world: apply a digital level (`None` = floating).
    pub fn set_external(&mut self, pin: u8, level: Option<bool>) {
        if let Some(p) = self.pins.get_mut(pin as usize) {
            self.version += (p.external != level) as u64;
            p.external = level;
        }
    }
    /// Outside world: apply an analog voltage (volts).
    pub fn set_external_analog(&mut self, pin: u8, volts: f32) {
        if let Some(p) = self.pins.get_mut(pin as usize) {
            self.version += (p.analog != volts) as u64;
            p.analog = volts;
        }
    }
    /// Digital level as the MCU sees it (PINx): effective driven level when driven (output, or
    /// an alternate function such as USART TX), else the external level, else the pull-up, else low.
    pub fn read_pin(&self, pin: u8) -> bool {
        match self.pins.get(pin as usize) {
            Some(p) => Self::driven(p).unwrap_or_else(|| p.external.unwrap_or(p.pullup)),
            None => false,
        }
    }
    pub fn read_analog(&self, pin: u8) -> f32 {
        self.pins.get(pin as usize).map_or(0.0, |p| p.analog)
    }
    /// Take all output changes logged since the last call.
    pub fn drain_events(&mut self) -> Vec<PinEvent> {
        std::mem::take(&mut self.events)
    }
    /// Clear MCU-side state; externally applied levels stay.
    pub fn reset(&mut self) {
        self.version += 1;
        for p in &mut self.pins {
            *p = Pin {
                external: p.external,
                analog: p.analog,
                ..Pin::default()
            };
        }
        self.events.clear();
        if let Some(l) = &mut self.edge_log {
            l.clear();
        }
        self.window_start = self.now;
        self.timing = vec![PinTiming::default(); self.pins.len()];
        for t in &mut self.timing {
            t.since = self.now;
        }
    }
}

/// Shared state handed to peripherals on every call.
pub struct Ctx<'a> {
    pub irq: &'a mut IrqController,
    pub pins: &'a mut PinBus,
}

/// A memory-mapped peripheral. One implementation per file under `core/src/mcu/`.
pub trait Peripheral {
    /// Data-space addresses this peripheral owns (disjoint from all others).
    fn addresses(&self) -> &[RangeInclusive<u16>];
    /// `stored` is the byte currently in the data space (plain RAM behaviour by default).
    fn read(&mut self, _addr: u16, stored: u8, _ctx: &mut Ctx) -> u8 {
        stored
    }
    /// Returns the value to store in the data space.
    fn write(&mut self, _addr: u16, value: u8, _stored: u8, _ctx: &mut Ctx) -> u8 {
        value
    }
    /// SBI/CBI: only bit `bit` is written (to `set`). Default is read-modify-write via
    /// `read`/`write`. Override for write-1-to-clear flags and PINx toggles so the other
    /// bits are not presented to `write` (timer16 should adopt this hook).
    fn write_bit(&mut self, addr: u16, bit: u8, set: bool, stored: u8, ctx: &mut Ctx) -> u8 {
        let cur = self.read(addr, stored, ctx);
        let m = 1u8 << (bit & 7);
        let v = if set { cur | m } else { cur & !m };
        self.write(addr, v, stored, ctx)
    }
    /// Advance by `cycles` CPU cycles (the exact cost of the instruction or interrupt entry
    /// just executed; may be > 1, so handle it arithmetically, not by assuming 1).
    fn tick(&mut self, cycles: u32, ctx: &mut Ctx);
    /// Lower bound, in CPU cycles, on how far this peripheral can be advanced in one lump
    /// without producing an observable effect (interrupt raise/clear, pin change, new flag
    /// or output edge). The contract: while less than this many cycles have accumulated since
    /// the last `tick`, calling `tick` once with the sum must leave the peripheral in exactly
    /// the state the per-instruction ticks would, and must not touch `irq` or `pins`.
    /// `u64::MAX` means idle. The default `0` means "tick me after every instruction", which
    /// is always correct. Called right after a tick, with the interrupt and pin state as of
    /// then; register accesses and interrupt entries always flush pending cycles first, so
    /// implementations need not consider them.
    fn cycles_until_event(&self, _irq: &IrqController, _pins: &PinBus) -> u64 {
        0
    }
    /// The CPU took `vector` (its pending bit is already cleared). Clear the hardware flag here.
    fn on_irq_ack(&mut self, _vector: u8, _ctx: &mut Ctx) {}
    /// Return to power-on state.
    fn reset(&mut self) {}
}

pub(crate) struct Shared {
    pub peripherals: Vec<Box<dyn Peripheral>>,
    /// Owner index per data address (`0..=ext_io_end`).
    pub owner: Vec<Option<u16>>,
    pub irq: IrqController,
    pub pins: PinBus,
    /// Cycles executed by the CPU but not yet handed to the peripherals (`Mcu::run_cycles`
    /// batches ticks between events; see `Peripheral::cycles_until_event`).
    pub pending: u64,
    /// Flush when `pending` reaches this many cycles.
    pub deadline: u64,
    /// Set when the CPU touched a peripheral register or took an interrupt.
    pub accessed: bool,
}

/// Longest lump handed to a single `tick` (`tick` takes a `u32`).
const MAX_LUMP: u64 = 1 << 30;

impl Shared {
    /// Tick every peripheral with the pending cycles (a no-op when there are none).
    pub fn flush(&mut self) {
        while self.pending > 0 {
            let n = self.pending.min(MAX_LUMP);
            self.pending -= n;
            self.pins.advance(n);
            let mut ctx = Ctx {
                irq: &mut self.irq,
                pins: &mut self.pins,
            };
            for p in &mut self.peripherals {
                p.tick(n as u32, &mut ctx);
            }
        }
    }
    /// Recompute `deadline` from the peripherals. Only valid with nothing pending.
    pub fn refresh_deadline(&mut self) {
        let mut d = MAX_LUMP;
        for p in &self.peripherals {
            d = d.min(p.cycles_until_event(&self.irq, &self.pins));
            if d == 0 {
                break;
            }
        }
        self.deadline = d;
    }
}

/// `IoBus` that routes CPU accesses to the owning peripheral.
pub(crate) struct McuBus(pub Rc<RefCell<Shared>>);

impl IoBus for McuBus {
    fn read(&mut self, addr: u16, stored: u8) -> u8 {
        let mut s = self.0.borrow_mut();
        let s = &mut *s;
        match s.owner.get(addr as usize).copied().flatten() {
            Some(i) => {
                s.flush();
                s.accessed = true;
                let mut ctx = Ctx {
                    irq: &mut s.irq,
                    pins: &mut s.pins,
                };
                s.peripherals[i as usize].read(addr, stored, &mut ctx)
            }
            None => stored,
        }
    }
    fn write(&mut self, addr: u16, value: u8, stored: u8) -> u8 {
        let mut s = self.0.borrow_mut();
        let s = &mut *s;
        match s.owner.get(addr as usize).copied().flatten() {
            Some(i) => {
                s.flush();
                s.accessed = true;
                let mut ctx = Ctx {
                    irq: &mut s.irq,
                    pins: &mut s.pins,
                };
                s.peripherals[i as usize].write(addr, value, stored, &mut ctx)
            }
            None => value,
        }
    }
    fn write_bit(&mut self, addr: u16, bit: u8, set: bool, stored: u8) -> u8 {
        let mut s = self.0.borrow_mut();
        let s = &mut *s;
        match s.owner.get(addr as usize).copied().flatten() {
            Some(i) => {
                s.flush();
                s.accessed = true;
                let mut ctx = Ctx {
                    irq: &mut s.irq,
                    pins: &mut s.pins,
                };
                s.peripherals[i as usize].write_bit(addr, bit, set, stored, &mut ctx)
            }
            None => {
                let m = 1u8 << (bit & 7);
                if set {
                    stored | m
                } else {
                    stored & !m
                }
            }
        }
    }
    fn pending_interrupt(&mut self) -> Option<u8> {
        let mut s = self.0.borrow_mut();
        let s = &mut *s;
        s.irq.pending_interrupt()?;
        s.flush();
        s.accessed = true;
        let v = s.irq.acknowledge()?;
        let mut ctx = Ctx {
            irq: &mut s.irq,
            pins: &mut s.pins,
        };
        for p in &mut s.peripherals {
            p.on_irq_ack(v, &mut ctx);
        }
        Some(v)
    }
}
