//! Oscilloscope trace acquisition: time-resolved voltages of probed nets, stamped in simulation
//! time (CPU cycles of the emulated board, so the axis is independent of the speed slider).
//!
//! * Worker side ([`Tracer`]): after every emulator chunk (125 us of emulated time with a
//!   circuit) it replays the MCU pin changes of that chunk (`PinBus` edge log, cycle-exact to
//!   the instruction) and re-solves the circuit at each one, so a 490 Hz / 980 Hz PWM or a 9600
//!   baud TX line shows its real edges, not chunk-aligned ones. At most [`MAX_EDGE_SOLVES`]
//!   solves per chunk; faster toggling degrades to the chunk-end sample.
//! * [`TraceStore`]: per probe a bounded ring of `(cycle, volts)` that records changes only
//!   (zero-order hold: a sample holds until the next one), shared with the UI-facing handle,
//!   which pulls display-sized, min/max-decimated windows from it.
//!
//! Nothing here runs while no trace is set: the worker holds `None` and the pin bus logs nothing.
use pinboard_core::circuit::{Circuit, CircuitState, Node};
use pinboard_core::mcu::bus::{Pin, PinBus};
use pinboard_core::mcu::Mcu;
use std::collections::VecDeque;
use std::sync::Mutex;

/// Samples kept per probe (older ones are dropped).
pub const TRACE_CAP: usize = 200_000;
/// Re-solves per chunk for exact edge times.
pub const MAX_EDGE_SOLVES: usize = 32;
/// Most columns a pull may ask for.
pub const MAX_COLS: usize = 4096;
/// Voltage change below which a new solve counts as the same sample.
const SAME_V: f32 = 1e-6;

/// Sample voltage; `NaN` marks an open (floating / unsolved) net.
type Ring = VecDeque<(u64, f32)>;

fn same(a: f32, b: f32) -> bool {
    (a.is_nan() && b.is_nan()) || (a - b).abs() <= SAME_V
}

/// One probe's points in a pull: `t` seconds of simulation time, `v` volts (`None` = open).
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize)]
pub struct TraceChannel {
    pub key: String,
    pub t: Vec<f64>,
    pub v: Vec<Option<f32>>,
}

/// Result of [`TraceStore::pull`]. The signal is a step function: each point holds until the next
/// and the last point holds until `t_end`.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize)]
pub struct TracePull {
    /// Bumped on every reset/load; times restart at 0 when it changes.
    pub epoch: u64,
    /// Simulation time recorded so far (seconds).
    pub t_end: f64,
    /// Start of the returned window (seconds).
    pub t_start: f64,
    /// The caller's `known` matched: nothing new, `channels` is empty.
    pub unchanged: bool,
    pub channels: Vec<TraceChannel>,
}

pub struct TraceStore {
    epoch: u64,
    /// Recorded time in cycles.
    now: u64,
    clock_hz: f64,
    cap: usize,
    keys: Vec<String>,
    rings: Vec<Ring>,
}

impl TraceStore {
    pub fn new(clock_hz: f64, cap: usize) -> Self {
        TraceStore {
            epoch: 0,
            now: 0,
            clock_hz,
            cap: cap.max(2),
            keys: Vec::new(),
            rings: Vec::new(),
        }
    }
    pub fn epoch(&self) -> u64 {
        self.epoch
    }
    pub fn now_cycles(&self) -> u64 {
        self.now
    }
    /// Samples stored for probe `idx`.
    pub fn len(&self, idx: usize) -> usize {
        self.rings.get(idx).map_or(0, VecDeque::len)
    }
    pub fn is_empty(&self) -> bool {
        self.rings.iter().all(VecDeque::is_empty)
    }
    /// Time restarts: new epoch, empty rings.
    pub fn clear(&mut self) {
        self.epoch += 1;
        self.now = 0;
        self.rings.iter_mut().for_each(VecDeque::clear);
    }
    /// Replace the probe list. A probe keeps its ring only if `keep[i]` (same key, same node).
    pub fn set_keys(&mut self, keys: Vec<String>, keep: &[bool]) {
        let mut old: Vec<(String, Ring)> = std::mem::take(&mut self.keys)
            .into_iter()
            .zip(std::mem::take(&mut self.rings))
            .collect();
        self.rings = keys
            .iter()
            .enumerate()
            .map(|(i, k)| match old.iter().position(|(ok, _)| ok == k) {
                Some(j) if keep.get(i).copied().unwrap_or(false) => old.swap_remove(j).1,
                _ => Ring::new(),
            })
            .collect();
        self.keys = keys;
    }
    /// Record `v` for probe `idx` at cycle `t` (`None` = open). Unchanged values are not stored.
    pub fn push(&mut self, idx: usize, t: u64, v: Option<f32>) {
        let v = v.unwrap_or(f32::NAN);
        let cap = self.cap;
        let Some(r) = self.rings.get_mut(idx) else {
            return;
        };
        match r.back().copied() {
            Some((_, lv)) if same(lv, v) => {}
            Some((lt, _)) if t <= lt => {
                // Same instant: the later solve wins; drop it if it now equals the one before.
                r.pop_back();
                if !r.back().is_some_and(|&(_, pv)| same(pv, v)) {
                    r.push_back((lt, v));
                }
            }
            _ => {
                r.push_back((t, v));
                if r.len() > cap {
                    r.pop_front();
                }
            }
        }
        self.now = self.now.max(t);
    }
    /// Recorded time reaches `t` cycles.
    pub fn advance(&mut self, t: u64) {
        self.now = self.now.max(t);
    }

    /// The last `window_s` seconds of simulation time as at most `2 * cols + 2` points per probe.
    /// With fewer samples than that the points are the exact samples; otherwise each of `cols`
    /// equal columns keeps its minimum and its maximum (so a one-sample glitch survives).
    /// `known = (epoch, t_end)` of the previous pull: if both are unchanged, returns `unchanged`.
    pub fn pull(&self, window_s: f64, cols: usize, known: Option<(u64, f64)>) -> TracePull {
        let t_end = self.now as f64 / self.clock_hz;
        let mut out = TracePull {
            epoch: self.epoch,
            t_end,
            ..TracePull::default()
        };
        if known == Some((self.epoch, t_end)) {
            out.unchanged = true;
            return out;
        }
        let cols = cols.clamp(1, MAX_COLS);
        let win = if window_s.is_finite() && window_s > 0.0 {
            (window_s * self.clock_hz).max(1.0)
        } else {
            1.0
        };
        let t1 = self.now as f64;
        let t0 = (t1 - win).max(0.0);
        out.t_start = t0 / self.clock_hz;
        out.channels = self
            .keys
            .iter()
            .zip(&self.rings)
            .map(|(k, r)| {
                let (t, v) = window_points(r, t0, t1, cols);
                TraceChannel {
                    key: k.clone(),
                    t: t.iter().map(|&c| c / self.clock_hz).collect(),
                    v,
                }
            })
            .collect();
        out
    }
}

fn opt(v: f32) -> Option<f32> {
    (!v.is_nan()).then_some(v)
}

/// Points (cycles as f64, volts) of ring `r` over `[t0, t1]`: an anchor at `t0` holding the value
/// in effect there, the samples, and an end point at `t1`.
fn window_points(r: &Ring, t0: f64, t1: f64, cols: usize) -> (Vec<f64>, Vec<Option<f32>>) {
    let first = r.partition_point(|&(t, _)| (t as f64) <= t0);
    let anchor = first.checked_sub(1).map(|i| r[i].1);
    let inside: Vec<(u64, f32)> = r.iter().skip(first).copied().collect();
    if anchor.is_none() && inside.is_empty() {
        return (Vec::new(), Vec::new());
    }
    let mut pts: Vec<(f64, f32)> = Vec::new();
    let last_v = inside.last().map(|s| s.1).or(anchor).unwrap_or(f32::NAN);
    if inside.len() < 2 * cols {
        if let Some(a) = anchor {
            pts.push((t0, a));
        }
        pts.extend(inside.iter().map(|&(t, v)| (t as f64, v)));
    } else {
        // Min/max per column; the value carried into a column counts as one of its candidates.
        let w = (t1 - t0) / cols as f64;
        let mut cur = anchor.unwrap_or(inside[0].1);
        let mut i = 0;
        for c in 0..cols {
            let lo = t0 + w * c as f64;
            let hi = if c + 1 == cols { f64::INFINITY } else { lo + w };
            // (time, volts) of the lowest / highest non-open candidate.
            let mut mn = (!cur.is_nan()).then_some((lo, cur));
            let mut mx = mn;
            let mut last = cur;
            while i < inside.len() && (inside[i].0 as f64) < hi {
                let (t, v) = (inside[i].0 as f64, inside[i].1);
                if !v.is_nan() {
                    if mn.is_none_or(|m| v < m.1) {
                        mn = Some((t, v));
                    }
                    if mx.is_none_or(|m| v > m.1) {
                        mx = Some((t, v));
                    }
                }
                last = v;
                i += 1;
            }
            match (mn, mx) {
                (Some(a), Some(b)) => {
                    if a.0 <= b.0 {
                        pts.push(a);
                        if a != b {
                            pts.push(b);
                        }
                    } else {
                        pts.push(b);
                        pts.push(a);
                    }
                }
                _ => pts.push((lo, f32::NAN)),
            }
            cur = last;
        }
    }
    if pts.last().is_none_or(|p| p.0 < t1) {
        pts.push((t1, last_v));
    }
    (
        pts.iter().map(|p| p.0).collect(),
        pts.iter().map(|p| opt(p.1)).collect(),
    )
}

/// Worker-side acquisition state for the probes of one session.
pub struct Tracer {
    nodes: Vec<(String, Node)>,
    /// Drive state of every pin at the end of the last chunk, advanced edge by edge on replay.
    pins: Vec<Pin>,
    /// Bus clock and CPU cycle count at the end of the last chunk.
    bus_now: u64,
    cycles: u64,
}

impl Tracer {
    pub fn new(nodes: Vec<(String, Node)>) -> Self {
        Tracer {
            nodes,
            pins: Vec::new(),
            bus_now: 0,
            cycles: 0,
        }
    }
    pub fn nodes(&self) -> &[(String, Node)] {
        &self.nodes
    }
    /// True once `rebase` has captured a session's pins.
    pub fn attached(&self) -> bool {
        !self.pins.is_empty()
    }
    /// Start tracking from the MCU's present state (after load / reset / (re)arming).
    pub fn rebase(&mut self, mcu: &Mcu) {
        mcu.with_pins(|p| {
            p.set_edge_log(true);
            p.take_edges();
            self.pins = p.pins_snapshot();
            self.bus_now = p.now();
        });
        self.cycles = mcu.cpu.cycles;
    }
    /// Stop logging pin edges (trace switched off).
    pub fn detach(&self, mcu: &Mcu) {
        mcu.with_pins(|p| p.set_edge_log(false));
    }

    fn sample(&self, store: &mut TraceStore, circuit: &Circuit, st: &CircuitState, t: u64) {
        for (i, (_, n)) in self.nodes.iter().enumerate() {
            let v = circuit
                .voltage(st, n)
                .filter(|v| v.is_finite())
                .map(|v| v as f32);
            store.push(i, t, v);
        }
    }

    /// Record the present (already solved) state of the circuit at the current cycle. Call after
    /// `rebase` and whenever the probe list or circuit changed while no time passes.
    pub fn snapshot_now(&self, store: &Mutex<TraceStore>, mcu: &Mcu, circuit: Option<&Circuit>) {
        let mut s = store.lock().unwrap_or_else(|e| e.into_inner());
        let t = mcu.cpu.cycles;
        match circuit.and_then(|c| c.state().map(|st| (c, st))) {
            Some((c, st)) => self.sample(&mut s, c, st, t),
            None => (0..self.nodes.len()).for_each(|i| s.push(i, t, None)),
        }
        s.advance(t);
    }

    /// One chunk ran (`circuit` was updated for its final pin state). Replays the chunk's pin
    /// edges for exact transition times, then records the end state.
    ///
    /// `taken`: edges already consumed from the pin bus by the timed run loop (K5), which
    /// replace the bus log for this chunk.
    pub fn chunk(
        &mut self,
        store: &Mutex<TraceStore>,
        mcu: &Mcu,
        circuit: Option<&Circuit>,
        taken: Option<Vec<pinboard_core::mcu::bus::PinEdge>>,
    ) {
        let (edges, bus_end) = mcu.with_pins(|p| (p.take_edges(), p.now()));
        let edges = match taken {
            Some(t) => t,
            None => edges,
        };
        let end = mcu.cpu.cycles;
        let mut s = store.lock().unwrap_or_else(|e| e.into_inner());
        let mut solves = 0;
        let mut i = 0;
        while i < edges.len() {
            let at = edges[i].at;
            while i < edges.len() && edges[i].at == at {
                let e = &edges[i];
                if let Some(p) = self.pins.get_mut(e.pin as usize) {
                    p.output = e.state.output;
                    p.out_level = e.state.out_level;
                    p.override_level = e.state.override_level;
                    p.alt_drive = e.state.alt_drive;
                    p.pullup = e.state.pullup;
                }
                i += 1;
            }
            let Some(c) = circuit else { continue };
            if solves < MAX_EDGE_SOLVES && at < bus_end {
                solves += 1;
                let t = (self.cycles + at.saturating_sub(self.bus_now)).min(end);
                if let Ok(st) = c.solve(&PinBus::from_pins(self.pins.clone())) {
                    self.sample(&mut s, c, &st, t);
                }
            }
        }
        match circuit.and_then(|c| c.state().map(|st| (c, st))) {
            Some((c, st)) => self.sample(&mut s, c, st, end),
            None => (0..self.nodes.len()).for_each(|i| s.push(i, end, None)),
        }
        s.advance(end);
        self.bus_now = bus_end;
        self.cycles = end;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HZ: f64 = 1000.0;
    fn store() -> TraceStore {
        let mut s = TraceStore::new(HZ, 8);
        s.set_keys(vec!["a".into()], &[false]);
        s
    }

    #[test]
    fn push_keeps_changes_only_and_is_bounded() {
        let mut s = store();
        for t in 0..100u64 {
            s.push(0, t, Some((t % 2) as f32));
        }
        assert_eq!(s.len(0), 8, "ring is bounded");
        s.push(0, 200, Some(1.0)); // 99 % 2 = 1: unchanged
        assert_eq!(s.len(0), 8);
        assert_eq!(s.now_cycles(), 200);
        s.push(0, 300, Some(1.0));
        s.push(0, 300, Some(2.0)); // later change wins
        let p = s.pull(10.0, 100, None);
        let c = &p.channels[0];
        assert_eq!(c.v.last().copied().flatten(), Some(2.0));
        assert!(c.t.windows(2).all(|w| w[0] <= w[1]), "monotonic");
    }

    #[test]
    fn pull_raw_anchor_and_hold() {
        let mut s = store();
        s.push(0, 100, Some(5.0));
        s.push(0, 300, Some(0.0));
        s.advance(500);
        // window = last 0.3 s = cycles 200..500: anchor 5 V at 0.2, edge to 0 at 0.3, end hold at 0.5.
        let p = s.pull(0.3, 50, None);
        let c = &p.channels[0];
        assert_eq!(c.t, vec![0.2, 0.3, 0.5]);
        assert_eq!(c.v, vec![Some(5.0), Some(0.0), Some(0.0)]);
        assert!((p.t_end - 0.5).abs() < 1e-12);
        assert!(s.pull(0.3, 50, Some((p.epoch, p.t_end))).unchanged);
        assert!(!s.pull(0.3, 50, Some((p.epoch + 1, p.t_end))).unchanged);
    }

    #[test]
    fn decimation_keeps_single_sample_glitch() {
        let mut s = TraceStore::new(1e6, 100_000);
        s.set_keys(vec!["a".into()], &[false]);
        s.push(0, 0, Some(0.0));
        s.push(0, 50_001, Some(5.0)); // one-cycle spike
        s.push(0, 50_002, Some(0.0));
        for t in (60_000..100_000u64).step_by(2) {
            s.push(0, t, Some(((t / 2) % 2) as f32 * 0.5)); // dense ripple, forces decimation
        }
        let p = s.pull(1.0, 10, None);
        let c = &p.channels[0];
        assert!(c.t.len() <= 2 * 10 + 1, "{} points", c.t.len());
        assert!(
            c.v.iter().flatten().any(|&v| v == 5.0),
            "glitch lost: {:?}",
            c.v
        );
        assert!(c.t.windows(2).all(|w| w[0] <= w[1]));
    }

    #[test]
    fn clear_bumps_epoch_and_restarts_time() {
        let mut s = store();
        s.push(0, 10, Some(1.0));
        let e = s.epoch();
        s.clear();
        assert_eq!(s.epoch(), e + 1);
        assert_eq!(s.now_cycles(), 0);
        assert!(s.pull(1.0, 10, None).channels[0].t.is_empty());
    }

    #[test]
    fn set_keys_keeps_only_unchanged_probes() {
        let mut s = TraceStore::new(HZ, 8);
        s.set_keys(vec!["a".into(), "b".into()], &[false, false]);
        s.push(0, 1, Some(1.0));
        s.push(1, 1, Some(2.0));
        s.set_keys(vec!["a".into(), "b".into()], &[true, false]);
        assert_eq!(s.len(0), 1);
        assert_eq!(s.len(1), 0, "moved probe starts empty");
        s.set_keys(vec![], &[]);
        assert!(s.pull(1.0, 4, None).channels.is_empty());
    }
}
