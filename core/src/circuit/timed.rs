//! K5: the timed run loop. A circuit that holds at least one active timed part (servo, shift
//! register, HC-SR04, encoder, bouncing button) runs the MCU through [`Circuit::run_timed`]
//! instead of a plain `Mcu::run_cycles` plus `update`:
//!
//! 1. The MCU runs up to the next scheduled output change of any part (or the end of the call),
//!    so a change lands on the first instruction boundary at or after its cycle.
//! 2. The pin edge log (cycle-exact, see `PinBus::set_edge_log`) is replayed in time order, merged
//!    with the due part events. After each distinct time the circuit is solved with the pin state
//!    and the parts' drive states of that instant, and every timed part `observe`s the net
//!    voltages of its pins (logic levels with 0.6 / 0.3 VCC hysteresis are the part's business, see
//!    [`super::part::schmitt`]). A part whose drive changed makes the loop solve again at the same
//!    time, so a cascade (74HC595 Q7S into the next SER) settles within the instant.
//! 3. The levels at the end are pushed to the MCU input pins as usual (`Circuit::update`).
//!
//! Without an active timed part none of this runs and the pin bus logs nothing extra.
use super::circuit::Circuit;
use super::solver::SolveError;
use crate::cpu::CpuError;
use crate::mcu::bus::{Pin, PinBus, PinEdge};
use crate::mcu::Mcu;

/// Solves per distinct edge time before the loop gives up settling a cascade.
const SETTLE_PASSES: usize = 8;
/// Longest AVR instruction in cycles (the MCU may overshoot a requested stop by this much).
const MAX_INSN_CYCLES: u64 = 8;
/// Event firings in one service before the loop gives up on a part whose `fire` never consumes
/// its event.
const MAX_FIRES: usize = 10_000;
/// Service rounds in one `run_timed` call before it returns (guards against a part that never
/// consumes its event).
const MAX_ROUNDS: usize = 1_000_000;

/// Why a timed run stopped.
#[derive(Debug, Clone, PartialEq)]
pub enum RunError {
    Cpu(CpuError),
    Solve(SolveError),
    /// A cascade of part drive changes did not settle within `SETTLE_PASSES` solves.
    SettleLimit {
        at: u64,
    },
    /// A part kept an event due although `fire` ran (it never clears it).
    StuckEvent {
        at: u64,
    },
}

impl std::fmt::Display for RunError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RunError::Cpu(e) => write!(f, "{e}"),
            RunError::Solve(e) => write!(f, "{e}"),
            RunError::SettleLimit { at } => {
                write!(f, "timed settle limit reached at cycle {at}")
            }
            RunError::StuckEvent { at } => {
                write!(f, "timed part event at cycle {at} never clears")
            }
        }
    }
}
impl std::error::Error for RunError {}

/// Per-circuit state of the timed loop.
#[derive(Debug, Default)]
pub struct TimedState {
    /// Some part needs the timed loop right now (cached, see `Circuit::refresh_timed`).
    pub(super) on: bool,
    /// A timed-capable part exists (their outputs are merged into every state).
    pub(super) any: bool,
    /// Bus cycle at the end of the last run or service (time of `set_input` events).
    pub(super) clock: u64,
    /// MCU-side pin state as of `clock`, advanced edge by edge during replay.
    pins: Vec<Pin>,
    /// Parts have observed a first state (no spurious edge on start).
    primed: bool,
    /// The edge log was switched on by this loop (so it may switch it off again).
    owns_log: bool,
    /// Keep a copy of the consumed edges for the oscilloscope tracer.
    keep: bool,
    kept: Vec<PinEdge>,
}

impl Circuit {
    /// True while some timed part needs [`Circuit::run_timed`] (always false without one).
    pub fn timed_active(&self) -> bool {
        self.timed.on
    }

    /// Recompute whether the timed loop is needed. Called after input changes and services.
    pub(super) fn refresh_timed(&mut self) {
        let mut on = false;
        let mut any = false;
        for p in &self.parts {
            if p.timed {
                any = true;
                on |= p.model.timed_now(&p.inputs);
            }
        }
        self.timed.on = on;
        self.timed.any = any;
    }

    /// Set the circuit's notion of "now" (bus cycles), used to time input changes made between
    /// runs. The engine calls it after (re)building the circuit.
    pub fn set_clock(&mut self, bus_now: u64) {
        self.timed.clock = bus_now;
        self.timed.primed = false;
    }

    /// Move the circuit's notion of "now" to the bus time `bus_now` without forgetting what the
    /// parts have observed. Call before injecting a part input (`set_input`) so the change is
    /// dated at the present and not at the end of the last timed run. `Circuit::update` does it
    /// for every plain chunk, so a part that turns active later never sees a stale clock.
    pub fn sync_clock(&mut self, bus_now: u64) {
        self.timed.clock = bus_now;
    }

    /// Hand the pin bus back before this circuit is dropped: turn the edge log off again if the
    /// timed loop switched it on and no scope tracer needs it (`keep_log`), so the log cannot
    /// grow without bound with nobody draining it.
    pub fn release(&mut self, mcu: &Mcu, keep_log: bool) {
        if self.timed.owns_log && !keep_log {
            mcu.with_pins(|p| {
                p.take_edges();
                p.set_edge_log(false);
            });
        }
        self.timed.owns_log = false;
    }

    /// Keep the pin edges the loop consumes, for [`Circuit::take_kept_edges`] (the scope).
    pub fn set_keep_edges(&mut self, keep: bool) {
        if !keep {
            self.timed.kept.clear();
        }
        self.timed.keep = keep;
    }

    /// Edges consumed by `run_timed` since the last call (empty unless `set_keep_edges(true)`).
    pub fn take_kept_edges(&mut self) -> Vec<PinEdge> {
        std::mem::take(&mut self.timed.kept)
    }

    /// Earliest scheduled output change of any timed part.
    pub fn next_event(&self) -> Option<u64> {
        self.parts
            .iter()
            .filter(|p| p.timed)
            .filter_map(|p| p.model.next_event())
            .min()
    }

    /// Merge the time-driven outputs of timed parts (servo angle) into the last state.
    pub(super) fn patch_timed_outputs(&mut self) {
        if !self.timed.any {
            return;
        }
        let Some(st) = self.state.as_mut() else {
            return;
        };
        for p in self.parts.iter().filter(|p| p.timed) {
            let mut out = st.part_outputs.remove(&p.id).unwrap_or_default();
            p.model.timed_outputs(&mut out);
            if !out.is_empty() {
                st.part_outputs.insert(p.id.clone(), out);
            }
        }
    }

    /// Run `mcu` for at least `cycles` more cycles with timed parts serviced exactly (see the
    /// module docs). The outcome does not depend on how a run is split into calls (the MCU never runs past a known event or a part's reaction delay, see `PartModel::min_event_latency`).
    pub fn run_timed(&mut self, mcu: &mut Mcu, cycles: u64) -> Result<(), RunError> {
        let (mut now, ver) = mcu.with_pins(|p| {
            if !p.edge_log_enabled() {
                p.set_edge_log(true);
                self.timed.owns_log = true;
            }
            self.timed.pins = p.pins_snapshot();
            (p.now(), p.version())
        });
        let target = now + cycles;
        // Observe the starting state (first run, or the pins moved outside a run: reset, host).
        if !self.timed.primed || self.last_version != Some(ver) {
            self.timed.clock = now;
            self.settle(now)?;
            self.timed.primed = true;
        }
        // Never run the MCU further in one step than the shortest delay a part needs to react to
        // an edge (minus the longest instruction), so every scheduled event is known before the
        // MCU reaches its cycle: the outcome is independent of how runs are split into calls.
        let step = self
            .parts
            .iter()
            .filter(|p| p.timed)
            .filter_map(|p| p.model.min_event_latency())
            .min()
            .map(|l| l.saturating_sub(MAX_INSN_CYCLES).max(1));
        let mut rounds = 0;
        loop {
            let mut stop = match self.next_event() {
                Some(e) if e < target => e.max(now),
                _ => target,
            };
            if let Some(s) = step {
                stop = stop.min(now + s);
            }
            if stop > now {
                mcu.run_cycles(stop - now).map_err(RunError::Cpu)?;
            }
            now = self.service(mcu)?;
            rounds += 1;
            if now >= target || rounds >= MAX_ROUNDS {
                break;
            }
        }
        self.refresh_timed();
        if !self.timed.on && self.timed.owns_log && !self.timed.keep {
            mcu.with_pins(|p| {
                p.take_edges();
                p.set_edge_log(false);
            });
            self.timed.owns_log = false;
        }
        Ok(())
    }

    /// Replay the edges logged since the last service in time order merged with due part
    /// events, then push the final levels to the MCU. Returns the bus time.
    fn service(&mut self, mcu: &mut Mcu) -> Result<u64, RunError> {
        let (edges, now) = mcu.with_pins(|p| (p.take_edges(), p.now()));
        let mut i = 0;
        let mut fires = 0usize;
        loop {
            let t_edge = edges.get(i).map(|e| e.at);
            let t_ev = self.next_event().filter(|&e| e <= now);
            // Equal timestamps: the pin edges of an instant are applied first, then the part
            // events due at that instant (`te <= x`), so a part reacts to the MCU state of its
            // own cycle. Pinned by `equal_timestamp_edges_come_before_events`.
            match (t_edge, t_ev) {
                (None, None) => break,
                (Some(te), ev) if ev.is_none_or(|x| te <= x) => {
                    while i < edges.len() && edges[i].at == te {
                        let e = &edges[i];
                        if let Some(p) = self.timed.pins.get_mut(e.pin as usize) {
                            p.output = e.state.output;
                            p.out_level = e.state.out_level;
                            p.override_level = e.state.override_level;
                            p.alt_drive = e.state.alt_drive;
                            p.pullup = e.state.pullup;
                        }
                        i += 1;
                    }
                    self.settle(te)?;
                }
                (_, Some(x)) => {
                    fires += 1;
                    if fires > MAX_FIRES {
                        return Err(RunError::StuckEvent { at: x });
                    }
                    let mut changed = false;
                    for p in self.parts.iter_mut().filter(|p| p.timed) {
                        changed |= p.model.fire(x);
                    }
                    self.dirty |= changed;
                    self.settle(x)?;
                }
                (Some(_), None) => unreachable!("covered by the first arm"),
            }
        }
        if self.timed.keep {
            self.timed.kept.extend(edges);
        }
        for p in self.parts.iter_mut().filter(|p| p.timed) {
            p.model.advance(now);
        }
        self.timed.clock = now;
        let r = mcu.with_pins(|p| self.update(p)).map_err(RunError::Solve);
        self.patch_timed_outputs();
        self.refresh_timed();
        r.map(|_| now)
    }

    /// Solve with the replayed pin state at time `t`, let every timed part observe, and repeat
    /// while a part's drive changes (cascades), at most `SETTLE_PASSES` times.
    fn settle(&mut self, t: u64) -> Result<(), RunError> {
        let vcc = self.opts.vcc;
        for pass in 1..=SETTLE_PASSES {
            let bus = PinBus::from_pins(self.timed.pins.clone());
            let st = self.solve(&bus).map_err(RunError::Solve)?;
            let mut changed = false;
            let mut volts: Vec<Option<f64>> = Vec::new();
            for p in self.parts.iter_mut().filter(|p| p.timed) {
                volts.clear();
                volts.extend(
                    p.nets
                        .iter()
                        .map(|&n| st.net_voltages.get(n).copied().flatten()),
                );
                p.model.advance(t);
                changed |= p.model.observe(&volts, vcc, t);
            }
            if !changed {
                return Ok(());
            }
            self.dirty = true;
            if pass == SETTLE_PASSES {
                return Err(RunError::SettleLimit { at: t });
            }
        }
        Ok(())
    }
}
