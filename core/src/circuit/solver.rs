//! Small DC solver: nodal analysis (dense Gaussian elimination, partial pivoting) with
//! piecewise-linear diode, switch and gated-source states. Pure f64, no panics on any input.

/// Tunable electrical constants (ohms, volts, milliamperes where named).
#[derive(Debug, Clone, PartialEq)]
pub struct SolverOptions {
    /// Series resistance of an MCU output pin.
    pub pin_out_ohm: f64,
    /// Input/hi-Z pin load to ground.
    pub hiz_ohm: f64,
    /// Internal pull-up to `vcc`.
    pub pullup_ohm: f64,
    pub vcc: f64,
    pub v3v3: f64,
    pub vin: f64,
    pub ioref: f64,
    pub button_closed_ohm: f64,
    pub button_open_ohm: f64,
    pub max_iterations: usize,
    pub max_nets: usize,
    /// |pin current| above this is flagged as overcurrent.
    pub overcurrent_ma: f64,
}

impl Default for SolverOptions {
    fn default() -> Self {
        SolverOptions {
            pin_out_ohm: 25.0,
            hiz_ohm: 1e9,
            pullup_ohm: 35e3,
            vcc: 5.0,
            v3v3: 3.3,
            vin: 5.0,
            ioref: 5.0,
            button_closed_ohm: 0.01,
            button_open_ohm: 1e12,
            max_iterations: 50,
            max_nets: 256,
            overcurrent_ma: 40.0,
        }
    }
}

/// Circuit element between dense node indices.
#[derive(Debug, Clone, PartialEq)]
pub enum Element {
    Resistor {
        a: usize,
        b: usize,
        ohm: f64,
    },
    /// Piecewise-linear diode: off below `vf` (leakage 1e-12 S), on above with `rs`.
    Led {
        anode: usize,
        cathode: usize,
        vf: f64,
        rs: f64,
    },
    /// Generalized piecewise-linear diode (anode -> cathode). Three regions:
    /// forward above `vf` (slope 1/`rs`), off between (leakage 1e-12 S), and, when `vz` is
    /// `Some`, reverse breakdown below `-vz` (slope 1/`rz`), which makes a zener.
    Diode {
        anode: usize,
        cathode: usize,
        vf: f64,
        rs: f64,
        vz: Option<f64>,
        rz: f64,
    },
    /// Switch between `a` and `b`: `on_ohm` when closed, `off_ohm` when open.
    Switch {
        a: usize,
        b: usize,
        on_ohm: f64,
        off_ohm: f64,
        control: SwitchControl,
    },
    /// Voltage source `volts` behind `ohm` from `node`, measured against `reference`
    /// (node voltage = V(reference) + volts at no load). With `supply` set, the source only
    /// exists while V(pos) - V(neg) >= `min_v` (a powered sensor output; off = high impedance).
    Source {
        node: usize,
        reference: usize,
        volts: f64,
        ohm: f64,
        supply: Option<Supply>,
    },
    /// Floating voltage source (battery, bench supply): `volts` between `pos` and `neg` behind
    /// `ohm`, stamped as its Norton equivalent, so it needs no extra unknown and works between any
    /// two nodes. A cluster of nodes without a rail or MCU pin that holds a battery is "referenced
    /// to the battery": the first battery's `neg` is shifted to 0 V in the result and the nodes
    /// are not reported floating. Current is positive out of `pos` into the circuit.
    Battery {
        pos: usize,
        neg: usize,
        volts: f64,
        ohm: f64,
    },
    /// Voltage source `volts` behind `ohm`, attached to `node`.
    Thevenin {
        node: usize,
        volts: f64,
        ohm: f64,
    },
    /// K3 bipolar transistor, piecewise linear (no Gummel-Poon). Base-emitter is a diode (`vbe` knee,
    /// `rb` slope). Regions: cutoff (base junction off, both branches leak), active (collector current
    /// `beta` x base current, an ideal current-controlled current source) and saturation (collector-emitter
    /// is `vce_sat` behind `rsat`, entered when that line carries less than `beta` x base current).
    /// `pnp` mirrors every voltage and current. Reported current: collector to emitter (negative for PNP).
    Bjt {
        c: usize,
        b: usize,
        e: usize,
        pnp: bool,
        vbe: f64,
        rb: f64,
        beta: f64,
        vce_sat: f64,
        rsat: f64,
    },
    /// K3 enhancement MOSFET, Shichman-Hodges level 1: cutoff below `vth`, triode, saturation
    /// (`kp` in A/V^2 already includes W/L, channel-length modulation 0.01 /V, no body diode).
    /// Solved by Newton iteration on the operating point (step-limited). `pmos` mirrors every voltage.
    /// Drain and source swap when the channel reverses. Reported current: drain to source.
    Mosfet {
        d: usize,
        g: usize,
        s: usize,
        pmos: bool,
        vth: f64,
        kp: f64,
    },
    /// K3 op-amp: voltage-controlled voltage source `gain` x (V(inp) - V(inn)) about the middle of its
    /// output range, behind `rout`, clamped to [V(vneg) + `drop_lo`, V(vpos) - `drop_hi`]. Inputs draw no
    /// current. Output is high impedance while V(vpos) - V(vneg) < `min_supply`. The output current is
    /// taken from `vpos` when sourcing and returned to `vneg` when sinking. Reported current: into `out`.
    OpAmp {
        inp: usize,
        inn: usize,
        out: usize,
        vpos: usize,
        vneg: usize,
        gain: f64,
        rout: f64,
        drop_hi: f64,
        drop_lo: f64,
        min_supply: f64,
        /// Output current limits in A (source out of `vpos`, sink into `vneg`): beyond them the output
        /// stage acts as a constant current source at the limit (continuous in the output voltage).
        source_limit: f64,
        sink_limit: f64,
    },
    /// K3 linear regulator: `out` = min(`volts`, V(vin) - V(gnd) - `dropout`) above `gnd` behind `rout`,
    /// current limit `ilimit` (constant current, output sags), input current = output + `iq`, cannot sink
    /// current, off below the dropout. Reported current: vin to out.
    Regulator {
        vin: usize,
        gnd: usize,
        out: usize,
        volts: f64,
        dropout: f64,
        rout: f64,
        ilimit: f64,
        iq: f64,
    },
    /// Artificial element whose state flips every iteration (tests non-convergence).
    Unstable {
        a: usize,
        b: usize,
    },
}

/// What opens or closes a `Switch`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SwitchControl {
    /// Fixed by the owning part (e.g. from a user input).
    Closed(bool),
    /// Closes when V(pos) - V(neg) rises above `close_above`, opens when it falls below
    /// `open_below`, and keeps its state in between (hysteresis within one solve). The state starts
    /// OFF (open) on every solve and does not persist across solves, so a switch whose voltage sits
    /// in the dead band between `open_below` and `close_above` is open. No shipped part uses this variant.
    Voltage {
        pos: usize,
        neg: usize,
        close_above: f64,
        open_below: f64,
    },
}

/// Supply condition of a `Source`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Supply {
    pub pos: usize,
    pub neg: usize,
    pub min_v: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SolveError {
    TooManyNets { nets: usize, max: usize },
    InvalidValue(String),
    Conflict { node: usize },
    Singular,
    NoConvergence { iterations: usize },
    NonFinite,
}

impl std::fmt::Display for SolveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SolveError::TooManyNets { nets, max } => write!(f, "{nets} nets exceed limit {max}"),
            SolveError::InvalidValue(s) => write!(f, "invalid value: {s}"),
            SolveError::Conflict { node } => write!(f, "node {node} forced to two voltages"),
            SolveError::Singular => write!(f, "singular matrix"),
            SolveError::NoConvergence { iterations } => {
                write!(f, "no convergence after {iterations} iterations")
            }
            SolveError::NonFinite => write!(f, "non-finite result"),
        }
    }
}
impl std::error::Error for SolveError {}

#[derive(Debug, Clone, PartialEq)]
pub struct Solution {
    /// Node voltages (volts).
    pub voltages: Vec<f64>,
    /// Per element, amperes: a->b, anode->cathode, or source into node (Thevenin).
    pub currents: Vec<f64>,
    /// Node has no conductive path (>= 0.1 uS) to a fixed or source node.
    pub floating: Vec<bool>,
    pub iterations: usize,
}

/// A battery is "overloaded" when its internal resistor drops more than this fraction of its EMF.
pub const OVERLOAD_FRACTION: f64 = 0.25;

/// True when `e` is a `Battery` whose internal drop at `current` (amperes, `Solution::currents`)
/// exceeds `OVERLOAD_FRACTION` of its open-circuit voltage: shorted, or fighting a stiffer source
/// (e.g. a 9 V battery on the 5 V rail). A 1 mV allowance keeps an unloaded 0 V supply quiet.
pub fn battery_overloaded(e: &Element, current: f64) -> bool {
    match *e {
        Element::Battery { volts, ohm, .. } => {
            current.abs() * ohm > OVERLOAD_FRACTION * volts.abs() + 1e-3
        }
        _ => false,
    }
}

const GMIN: f64 = 1e-12;
const LEAK: f64 = 1e-12;
const CONNECTED_G: f64 = 1e-7;

fn cond(ohm: f64) -> Result<f64, SolveError> {
    if !ohm.is_finite() || ohm <= 0.0 {
        return Err(SolveError::InvalidValue(format!("resistance {ohm}")));
    }
    Ok(1.0 / ohm.clamp(1e-6, 1e15))
}

fn finite(v: f64, what: &str) -> Result<f64, SolveError> {
    if v.is_finite() {
        Ok(v)
    } else {
        Err(SolveError::InvalidValue(format!("{what} {v}")))
    }
}

/// Validated per-element parameters: conductances `g` (on / forward), `g2` (off switch /
/// breakdown), voltages `v` (forward / source) and `v2` (breakdown).
#[derive(Clone, Copy, Default)]
struct P {
    g: f64,
    g2: f64,
    v: f64,
    v2: f64,
}

impl P {
    fn g(g: f64) -> P {
        P { g, ..P::default() }
    }
}

const OFF: u8 = 0;
const ON: u8 = 1;
const BREAKDOWN: u8 = 2;
/// K3 states (a BJT uses OFF / ON = active / SAT; an op-amp the region plus `SINK`; a regulator
/// OFF / ON = regulating / DROPOUT / LIMITED).
const SAT: u8 = 2;
const DROPOUT: u8 = 3;
const LIMITED: u8 = 4;
const IQ_LINEAR: u8 = 16;
const HIGH: u8 = 3;
const LOW: u8 = 4;
const SINK: u8 = 8;
/// Op-amp output at its current limit (combines with `SINK` for the direction).
const OPAMP_LIMITED: u8 = 32;
/// MOSFET channel-length modulation (1/V) and Newton step limit (V).
/// Cut-off BJT leakage (S): far below GMIN, so floating pins never look forward biased through it.
const BJT_LEAK: f64 = 1e-15;
const LAMBDA: f64 = 0.01;
const STEP_LIMIT: f64 = 3.0;
/// With a K3 element present, after this many iterations only one state may change per pass
/// (resolves symmetric cycles such as a flip-flop deterministically).
const SERIAL_AFTER: usize = 25;

/// Level-1 drain current for `uds >= 0` in the element's own polarity: (id, gm, gds).
fn mos_eval(ugs: f64, uds: f64, vth: f64, kp: f64) -> (f64, f64, f64) {
    let vov = ugs - vth;
    if vov <= 0.0 {
        return (0.0, 0.0, LEAK);
    }
    let (id0, gm0, gds0) = if uds < vov {
        (
            kp * (vov * uds - 0.5 * uds * uds),
            kp * uds,
            kp * (vov - uds),
        )
    } else {
        (0.5 * kp * vov * vov, kp * vov, 0.0)
    };
    let f = 1.0 + LAMBDA * uds;
    (id0 * f, gm0 * f, gds0 * f + id0 * LAMBDA + LEAK)
}

/// Orient a MOSFET operating point: (reversed, id, gm, gds, ugs, uds) of the effective source.
fn mos_oriented(ugs: f64, uds: f64, vth: f64, kp: f64) -> (bool, f64, f64, f64, f64, f64) {
    if uds >= 0.0 {
        let (id, gm, gds) = mos_eval(ugs, uds, vth, kp);
        (false, id, gm, gds, ugs, uds)
    } else {
        let (ugs_r, uds_r) = (ugs - uds, -uds);
        let (id, gm, gds) = mos_eval(ugs_r, uds_r, vth, kp);
        (true, id, gm, gds, ugs_r, uds_r)
    }
}

struct Sys<'a> {
    known: &'a [Option<f64>],
    idx: &'a [usize],
    a: Vec<Vec<f64>>,
    rhs: Vec<f64>,
}

impl Sys<'_> {
    fn entry(&mut self, row: usize, col: usize, val: f64) {
        if self.known[row].is_some() {
            return;
        }
        let r = self.idx[row];
        match self.known[col] {
            Some(v) => self.rhs[r] -= val * v,
            None => self.a[r][self.idx[col]] += val,
        }
    }
    /// Current `from` -> `to` = sum(k * V(node)) + ieq (a controlled source); `None` is a source or
    /// sink outside the circuit.
    fn flow(&mut self, from: Option<usize>, to: Option<usize>, terms: &[(usize, f64)], ieq: f64) {
        for &(n, k) in terms {
            if let Some(f) = from {
                self.entry(f, n, k);
            }
            if let Some(t) = to {
                self.entry(t, n, -k);
            }
        }
        if let Some(f) = from {
            if self.known[f].is_none() {
                self.rhs[self.idx[f]] -= ieq;
            }
        }
        if let Some(t) = to {
            if self.known[t].is_none() {
                self.rhs[self.idx[t]] += ieq;
            }
        }
    }
    /// Branch current a->b = g*(Va-Vb) + ieq.
    fn branch(&mut self, a: usize, b: usize, g: f64, ieq: f64) {
        self.entry(a, a, g);
        self.entry(a, b, -g);
        self.entry(b, b, g);
        self.entry(b, a, -g);
        if self.known[a].is_none() {
            self.rhs[self.idx[a]] -= ieq;
        }
        if self.known[b].is_none() {
            self.rhs[self.idx[b]] += ieq;
        }
    }
}

#[allow(clippy::needless_range_loop)]
fn gauss(mut a: Vec<Vec<f64>>, mut b: Vec<f64>) -> Result<Vec<f64>, SolveError> {
    let n = b.len();
    for c in 0..n {
        let mut p = c;
        for r in c + 1..n {
            if a[r][c].abs() > a[p][c].abs() {
                p = r;
            }
        }
        if a[p][c].abs().is_nan() || a[p][c].abs() < 1e-30 {
            return Err(SolveError::Singular);
        }
        a.swap(c, p);
        b.swap(c, p);
        for r in c + 1..n {
            let f = a[r][c] / a[c][c];
            if f != 0.0 {
                for k in c..n {
                    let v = a[c][k];
                    a[r][k] -= f * v;
                }
                let bc = b[c];
                b[r] -= f * bc;
            }
        }
    }
    let mut x = vec![0.0; n];
    for r in (0..n).rev() {
        let mut s = b[r];
        for k in r + 1..n {
            s -= a[r][k] * x[k];
        }
        x[r] = s / a[r][r];
    }
    Ok(x)
}

fn union_pair(p: &mut [usize], a: usize, b: usize) {
    let (ra, rb) = (find(p, a), find(p, b));
    p[ra] = rb;
}

fn find(p: &mut [usize], mut i: usize) -> usize {
    while p[i] != i {
        p[i] = p[p[i]];
        i = p[i];
    }
    i
}

/// Solve `n` nodes. `fixed` nodes are ideal voltage sources (rails).
pub fn solve(
    n: usize,
    fixed: &[(usize, f64)],
    elements: &[Element],
    opts: &SolverOptions,
) -> Result<Solution, SolveError> {
    if n > opts.max_nets {
        return Err(SolveError::TooManyNets {
            nets: n,
            max: opts.max_nets,
        });
    }
    let mut known: Vec<Option<f64>> = vec![None; n];
    for &(node, v) in fixed {
        let v = finite(v, "fixed voltage")?;
        let slot = known
            .get_mut(node)
            .ok_or_else(|| SolveError::InvalidValue(format!("node {node}")))?;
        match slot {
            Some(old) if (*old - v).abs() > 1e-9 => return Err(SolveError::Conflict { node }),
            _ => *slot = Some(v),
        }
    }
    // Validate elements once.
    let mut gs: Vec<P> = Vec::with_capacity(elements.len());
    for e in elements {
        let (nodes, p): (Vec<usize>, P) = match e {
            Element::Resistor { a, b, ohm } => (vec![*a, *b], P::g(cond(*ohm)?)),
            Element::Led {
                anode,
                cathode,
                vf,
                rs,
            } => (
                vec![*anode, *cathode],
                P {
                    v: finite(*vf, "forward voltage")?,
                    ..P::g(cond(*rs)?)
                },
            ),
            Element::Diode {
                anode,
                cathode,
                vf,
                rs,
                vz,
                rz,
            } => {
                let v2 = match vz {
                    Some(z) if finite(*z, "breakdown voltage")? > 0.0 => *z,
                    Some(z) => {
                        return Err(SolveError::InvalidValue(format!("breakdown voltage {z}")))
                    }
                    None => 0.0,
                };
                (
                    vec![*anode, *cathode],
                    P {
                        g: cond(*rs)?,
                        g2: if vz.is_some() { cond(*rz)? } else { 0.0 },
                        v: finite(*vf, "forward voltage")?,
                        v2,
                    },
                )
            }
            Element::Switch {
                a,
                b,
                on_ohm,
                off_ohm,
                control,
            } => {
                let mut nodes = vec![*a, *b];
                if let SwitchControl::Voltage {
                    pos,
                    neg,
                    close_above,
                    open_below,
                } = control
                {
                    nodes.extend([*pos, *neg]);
                    finite(*close_above, "close threshold")?;
                    finite(*open_below, "open threshold")?;
                }
                (
                    nodes,
                    P {
                        g: cond(*on_ohm)?,
                        g2: cond(*off_ohm)?,
                        ..P::default()
                    },
                )
            }
            Element::Source {
                node,
                reference,
                volts,
                ohm,
                supply,
            } => {
                let mut nodes = vec![*node, *reference];
                if let Some(s) = supply {
                    nodes.extend([s.pos, s.neg]);
                    finite(s.min_v, "supply threshold")?;
                }
                (
                    nodes,
                    P {
                        v: finite(*volts, "source voltage")?,
                        ..P::g(cond(*ohm)?)
                    },
                )
            }
            Element::Battery {
                pos,
                neg,
                volts,
                ohm,
            } => (
                vec![*pos, *neg],
                P {
                    v: finite(*volts, "battery voltage")?,
                    ..P::g(cond(*ohm)?)
                },
            ),
            Element::Thevenin { node, volts, ohm } => (
                vec![*node],
                P {
                    v: finite(*volts, "source voltage")?,
                    ..P::g(cond(*ohm)?)
                },
            ),
            Element::Bjt {
                c,
                b,
                e,
                vbe,
                rb,
                beta,
                vce_sat,
                rsat,
                ..
            } => {
                if !(finite(*beta, "beta")? > 0.0 && *beta <= 1e5) {
                    return Err(SolveError::InvalidValue(format!("beta {beta}")));
                }
                finite(*vce_sat, "saturation voltage")?;
                (
                    vec![*c, *b, *e],
                    P {
                        g: cond(*rb)?,
                        g2: cond(*rsat)?,
                        v: finite(*vbe, "base-emitter voltage")?,
                        ..P::default()
                    },
                )
            }
            Element::Mosfet {
                d, g, s, vth, kp, ..
            } => {
                finite(*vth, "threshold voltage")?;
                if !(finite(*kp, "transconductance")? > 0.0 && *kp <= 1e6) {
                    return Err(SolveError::InvalidValue(format!("transconductance {kp}")));
                }
                (vec![*d, *g, *s], P::default())
            }
            Element::OpAmp {
                inp,
                inn,
                out,
                vpos,
                vneg,
                gain,
                rout,
                drop_hi,
                drop_lo,
                min_supply,
                source_limit,
                sink_limit,
            } => {
                for (l, what) in [(source_limit, "source limit"), (sink_limit, "sink limit")] {
                    if finite(*l, what)? <= 0.0 {
                        return Err(SolveError::InvalidValue(format!("{what} {l}")));
                    }
                }
                if !(finite(*gain, "gain")? > 0.0 && *gain <= 1e9) {
                    return Err(SolveError::InvalidValue(format!("gain {gain}")));
                }
                finite(*drop_hi, "high drop")?;
                finite(*drop_lo, "low drop")?;
                finite(*min_supply, "minimum supply")?;
                (vec![*inp, *inn, *out, *vpos, *vneg], P::g(cond(*rout)?))
            }
            Element::Regulator {
                vin,
                gnd,
                out,
                volts,
                dropout,
                rout,
                ilimit,
                iq,
            } => {
                finite(*volts, "regulator voltage")?;
                finite(*dropout, "dropout")?;
                finite(*iq, "quiescent current")?;
                if finite(*ilimit, "current limit")? <= 0.0 {
                    return Err(SolveError::InvalidValue(format!("current limit {ilimit}")));
                }
                (vec![*vin, *gnd, *out], P::g(cond(*rout)?))
            }
            Element::Unstable { a, b } => (vec![*a, *b], P::g(1.0)),
        };
        if nodes.iter().any(|&x| x >= n) {
            return Err(SolveError::InvalidValue("node index out of range".into()));
        }
        gs.push(p);
    }
    let mut idx = vec![0usize; n];
    let mut m = 0;
    for i in 0..n {
        if known[i].is_none() {
            idx[i] = m;
            m += 1;
        }
    }
    let mut states: Vec<u8> = elements
        .iter()
        .map(|e| match e {
            Element::Switch {
                control: SwitchControl::Closed(c),
                ..
            } => u8::from(*c),
            Element::Source { supply: None, .. } | Element::Battery { .. } => ON,
            Element::OpAmp { .. } => ON,
            _ => OFF,
        })
        .collect();
    let has_k3 = elements.iter().any(|e| {
        matches!(
            e,
            Element::Bjt { .. }
                | Element::Mosfet { .. }
                | Element::OpAmp { .. }
                | Element::Regulator { .. }
        )
    });
    // MOSFET Newton operating points (ugs, uds) in the device's own polarity.
    let mut ops: Vec<[f64; 2]> = vec![[0.0; 2]; elements.len()];
    // State vectors seen so far (K3 circuits only): a repeat is a cycle, answered by serial updates.
    let mut seen: std::collections::HashSet<Vec<u8>> = std::collections::HashSet::new();
    let mut cycling = false;
    let mut v = vec![0.0; n];
    let mut iterations = 0;
    loop {
        iterations += 1;
        let mut sys = Sys {
            known: &known,
            idx: &idx,
            a: vec![vec![0.0; m]; m],
            rhs: vec![0.0; m],
        };
        for (i, row) in sys.a.iter_mut().enumerate() {
            row[i] += GMIN;
        }
        for (k, e) in elements.iter().enumerate() {
            let P { g, g2, v: pv, v2 } = gs[k];
            match *e {
                Element::Resistor { a, b, .. } => sys.branch(a, b, g, 0.0),
                Element::Led { anode, cathode, .. } | Element::Diode { anode, cathode, .. } => {
                    match states[k] {
                        ON => sys.branch(anode, cathode, g, -g * pv),
                        BREAKDOWN => sys.branch(anode, cathode, g2, g2 * v2),
                        _ => sys.branch(anode, cathode, LEAK, 0.0),
                    }
                }
                Element::Switch { a, b, .. } => {
                    sys.branch(a, b, if states[k] == ON { g } else { g2 }, 0.0)
                }
                Element::Source {
                    node, reference, ..
                } => {
                    if states[k] == ON {
                        sys.branch(node, reference, g, -g * pv);
                    }
                }
                Element::Battery { pos, neg, .. } => sys.branch(pos, neg, g, -g * pv),
                Element::Thevenin { node, .. } => {
                    sys.entry(node, node, g);
                    if known[node].is_none() {
                        sys.rhs[idx[node]] += g * pv;
                    }
                }
                Element::Unstable { a, b } => {
                    sys.branch(a, b, if states[k] == ON { 1.0 } else { 1e-3 }, 0.0)
                }
                Element::Bjt {
                    c,
                    b,
                    e,
                    pnp,
                    vbe,
                    beta,
                    vce_sat,
                    ..
                } => {
                    let sg = if pnp { -1.0 } else { 1.0 };
                    match states[k] {
                        OFF => {
                            sys.branch(b, e, BJT_LEAK, 0.0);
                            sys.branch(c, e, BJT_LEAK, 0.0);
                        }
                        SAT => {
                            sys.branch(b, e, g, -sg * g * vbe);
                            sys.branch(c, e, g2, -sg * g2 * vce_sat);
                        }
                        _ => {
                            sys.branch(b, e, g, -sg * g * vbe);
                            let gc = beta * g;
                            sys.flow(Some(c), Some(e), &[(b, gc), (e, -gc)], -sg * gc * vbe);
                        }
                    }
                }
                Element::Mosfet {
                    d,
                    g: gate,
                    s: src,
                    pmos,
                    vth,
                    kp,
                } => {
                    let sg = if pmos { -1.0 } else { 1.0 };
                    let (rev, id, gm, gds, ugs, uds) = mos_oriented(ops[k][0], ops[k][1], vth, kp);
                    let (dn, sn) = if rev { (src, d) } else { (d, src) };
                    sys.branch(dn, sn, gds, 0.0);
                    sys.flow(
                        Some(dn),
                        Some(sn),
                        &[(gate, gm), (sn, -gm)],
                        sg * (id - gm * ugs - gds * uds),
                    );
                }
                Element::OpAmp {
                    inp,
                    inn,
                    out,
                    vpos,
                    vneg,
                    gain,
                    drop_hi,
                    drop_lo,
                    source_limit,
                    sink_limit,
                    ..
                } => {
                    let st = states[k];
                    if st & OPAMP_LIMITED != 0 {
                        if st & SINK != 0 {
                            sys.flow(Some(vneg), Some(out), &[], -sink_limit);
                        } else {
                            sys.flow(Some(vpos), Some(out), &[], source_limit);
                        }
                    } else if st != OFF {
                        let from = Some(if st & SINK != 0 { vneg } else { vpos });
                        let ga = g * gain;
                        match st & !SINK {
                            HIGH => {
                                sys.flow(from, Some(out), &[(vpos, g), (out, -g)], -g * drop_hi)
                            }
                            LOW => sys.flow(from, Some(out), &[(vneg, g), (out, -g)], g * drop_lo),
                            _ => sys.flow(
                                from,
                                Some(out),
                                &[
                                    (inp, ga),
                                    (inn, -ga),
                                    (vpos, 0.5 * g),
                                    (vneg, 0.5 * g),
                                    (out, -g),
                                ],
                                0.5 * g * (drop_lo - drop_hi),
                            ),
                        }
                    }
                }
                Element::Regulator {
                    vin,
                    gnd,
                    out,
                    volts,
                    dropout,
                    ilimit,
                    iq,
                    ..
                } => {
                    // Quiescent current: constant, but linear in the last volt so a floating GND pin
                    // settles near the input instead of running away (always present, any region).
                    if states[k] & IQ_LINEAR != 0 {
                        sys.branch(vin, gnd, iq, 0.0);
                    } else {
                        sys.flow(Some(vin), Some(gnd), &[], iq);
                    }
                    match states[k] & !IQ_LINEAR {
                        ON => sys.flow(Some(vin), Some(out), &[(gnd, g), (out, -g)], g * volts),
                        DROPOUT => {
                            sys.flow(Some(vin), Some(out), &[(vin, g), (out, -g)], -g * dropout)
                        }
                        LIMITED => sys.flow(Some(vin), Some(out), &[], ilimit),
                        _ => {}
                    }
                }
            }
        }
        let x = gauss(sys.a, sys.rhs)?;
        for i in 0..n {
            v[i] = known[i].unwrap_or_else(|| x[idx[i]]);
        }
        if v.iter().any(|x| !x.is_finite()) {
            return Err(SolveError::NonFinite);
        }
        let mut changed = false;
        let serial = has_k3 && (iterations > SERIAL_AFTER || cycling);
        let mut turned_on = false;
        for (k, e) in elements.iter().enumerate() {
            let new = match *e {
                Element::Led { anode, cathode, .. } | Element::Diode { anode, cathode, .. } => {
                    let d = v[anode] - v[cathode];
                    if d > gs[k].v {
                        ON
                    } else if matches!(e, Element::Diode { vz: Some(_), .. }) && d < -gs[k].v2 {
                        BREAKDOWN
                    } else {
                        OFF
                    }
                }
                Element::Switch {
                    control:
                        SwitchControl::Voltage {
                            pos,
                            neg,
                            close_above,
                            open_below,
                        },
                    ..
                } => {
                    let d = v[pos] - v[neg];
                    if d > close_above {
                        ON
                    } else if d < open_below {
                        OFF
                    } else {
                        states[k]
                    }
                }
                Element::Source {
                    supply: Some(s), ..
                } => u8::from(v[s.pos] - v[s.neg] >= s.min_v),
                Element::Unstable { .. } => u8::from(states[k] != ON),
                Element::Bjt {
                    c,
                    b,
                    e,
                    pnp,
                    vbe,
                    beta,
                    vce_sat,
                    rsat,
                    ..
                } => {
                    let sg = if pnp { -1.0 } else { 1.0 };
                    let ib = gs[k].g * (sg * (v[b] - v[e]) - vbe);
                    let uce = sg * (v[c] - v[e]);
                    if ib <= 0.0 {
                        OFF
                    } else if states[k] != OFF && (uce - vce_sat) / rsat < beta * ib {
                        SAT
                    } else {
                        ON
                    }
                }
                Element::OpAmp {
                    inp,
                    inn,
                    out,
                    vpos,
                    vneg,
                    gain,
                    rout,
                    drop_hi,
                    drop_lo,
                    min_supply,
                    source_limit,
                    sink_limit,
                } => {
                    let (hi, lo) = (v[vpos] - drop_hi, v[vneg] + drop_lo);
                    if v[vpos] - v[vneg] < min_supply {
                        OFF
                    } else {
                        let t = gain * (v[inp] - v[inn]) + 0.5 * (hi + lo);
                        // A clamped output leaves its clamp through the linear region, never straight to
                        // the other rail (that would bang between the rails around a stable follower).
                        let region = match states[k] & !SINK & !OPAMP_LIMITED {
                            HIGH if t < hi && (cycling || t > lo) => ON,
                            LOW if t > lo && (cycling || t < hi) => ON,
                            _ if t >= hi => HIGH,
                            _ if t <= lo => LOW,
                            _ => ON,
                        };
                        // Output current into `out` (positive = sourcing).
                        let t = match region {
                            HIGH => hi,
                            LOW => lo,
                            _ => t,
                        };
                        let i = (t - v[out]) / rout;
                        // The limit test sees the output node only within the supply range: an
                        // unclamped excursion of an earlier pass must not trigger it. Like the clamp
                        // regions, a limit is left through the unlimited state, never straight into the
                        // opposite limit (a pure current source into a light load would swing between).
                        let vo = v[out].clamp(v[vneg], v[vpos]);
                        let il = (t - vo) / rout;
                        let was = states[k];
                        let was_lim = was & OPAMP_LIMITED != 0;
                        // A new limit is judged only when the region itself did not change this pass, so
                        // it never acts on the transient output of the previous region; a held limit
                        // survives region changes (a follower at the knee moves from linear to a clamp).
                        let settled = was_lim || region == was & !SINK;
                        let src_lim = settled && il > source_limit && (!was_lim || was & SINK == 0);
                        let snk_lim = settled && -il > sink_limit && (!was_lim || was & SINK != 0);
                        let limited = if src_lim || snk_lim { OPAMP_LIMITED } else { 0 };
                        let sink = if snk_lim {
                            SINK
                        } else if src_lim || i > 1e-12 {
                            0
                        } else if i < -1e-12 {
                            SINK
                        } else {
                            was & SINK
                        };
                        region | sink | limited
                    }
                }
                Element::Regulator {
                    vin,
                    gnd,
                    out,
                    volts,
                    dropout,
                    ilimit,
                    ..
                } => {
                    let vi = v[vin] - v[gnd] - dropout;
                    let target = vi.min(volts);
                    let i = (target - (v[out] - v[gnd])) * gs[k].g;
                    let iq_lin = if v[vin] - v[gnd] < 1.0 { IQ_LINEAR } else { 0 };
                    iq_lin
                        | if target <= 0.0 || i <= 0.0 {
                            OFF
                        } else if i > ilimit && states[k] & !IQ_LINEAR != OFF {
                            LIMITED
                        } else if vi < volts {
                            DROPOUT
                        } else {
                            ON
                        }
                }
                _ => states[k],
            };
            // One transistor may turn on per pass (lowest index first): a symmetric latch then falls
            // into one state instead of stalling at its unstable middle point.
            let new = if matches!(e, Element::Bjt { .. }) && states[k] == OFF && new != OFF {
                if turned_on {
                    changed = true;
                    OFF
                } else {
                    turned_on = true;
                    new
                }
            } else {
                new
            };
            if new != states[k] {
                changed = true;
                states[k] = new;
                if serial {
                    break;
                }
            }
        }
        for (k, e) in elements.iter().enumerate() {
            if let Element::Mosfet { d, g, s, pmos, .. } = *e {
                let sg = if pmos { -1.0 } else { 1.0 };
                let damp = if iterations > SERIAL_AFTER { 0.5 } else { 1.0 };
                let raw = [sg * (v[g] - v[s]), sg * (v[d] - v[s])];
                for (o, r) in ops[k].iter_mut().zip(raw) {
                    let step = (r - *o).clamp(-STEP_LIMIT, STEP_LIMIT) * damp;
                    if step.abs() > 1e-9 * (1.0 + o.abs()) {
                        changed = true;
                    }
                    *o += step;
                }
            }
        }
        if !changed {
            break;
        }
        if has_k3 && !seen.insert(states.clone()) {
            cycling = true;
        }
        if iterations >= opts.max_iterations {
            return Err(SolveError::NoConvergence { iterations });
        }
    }
    let mut currents = Vec::with_capacity(elements.len());
    let mut parent: Vec<usize> = (0..=n).collect(); // index n = "source"
    for (i, k) in known.iter().enumerate() {
        if k.is_some() {
            let (a, b) = (find(&mut parent, i), find(&mut parent, n));
            parent[a] = b;
        }
    }
    for (k, e) in elements.iter().enumerate() {
        let P { g, g2, v: pv, v2 } = gs[k];
        let (i, link) = match *e {
            Element::Resistor { a, b, .. } => ((v[a] - v[b]) * g, Some((a, b))),
            Element::Led { anode, cathode, .. } | Element::Diode { anode, cathode, .. } => {
                let d = v[anode] - v[cathode];
                match states[k] {
                    ON => ((d - pv) * g, Some((anode, cathode))),
                    BREAKDOWN => ((d + v2) * g2, Some((anode, cathode))),
                    _ => (d * LEAK, None),
                }
            }
            Element::Switch { a, b, .. } => {
                let on = states[k] == ON;
                (
                    (v[a] - v[b]) * if on { g } else { g2 },
                    on.then_some((a, b)),
                )
            }
            Element::Source {
                node, reference, ..
            } => {
                if states[k] == ON {
                    ((pv + v[reference] - v[node]) * g, Some((node, reference)))
                } else {
                    (0.0, None)
                }
            }
            Element::Battery { pos, neg, .. } => ((pv + v[neg] - v[pos]) * g, Some((pos, neg))),
            Element::Thevenin { node, .. } => ((pv - v[node]) * g, Some((node, n))),
            Element::Unstable { a, b } => (v[a] - v[b], None),
            Element::Bjt {
                c,
                b,
                e,
                pnp,
                vbe,
                beta,
                vce_sat,
                ..
            } => {
                let sg = if pnp { -1.0 } else { 1.0 };
                let ib = g * (sg * (v[b] - v[e]) - vbe);
                match states[k] {
                    OFF => ((v[c] - v[e]) * BJT_LEAK, None),
                    SAT => {
                        union_pair(&mut parent, b, e);
                        ((v[c] - v[e] - sg * vce_sat) * g2, Some((c, e)))
                    }
                    _ => {
                        union_pair(&mut parent, b, e);
                        (sg * beta * ib, None)
                    }
                }
            }
            Element::Mosfet {
                d,
                g: gate,
                s: src,
                pmos,
                vth,
                kp,
            } => {
                let sg = if pmos { -1.0 } else { 1.0 };
                let (rev, id, _, gds, _, _) =
                    mos_oriented(sg * (v[gate] - v[src]), sg * (v[d] - v[src]), vth, kp);
                let i = if rev { -sg * id } else { sg * id };
                (i, (gds >= CONNECTED_G).then_some((d, src)))
            }
            Element::OpAmp {
                inp,
                inn,
                out,
                vpos,
                vneg,
                gain,
                drop_hi,
                drop_lo,
                source_limit,
                sink_limit,
                ..
            } => {
                let st = states[k];
                if st == OFF {
                    (0.0, None)
                } else if st & OPAMP_LIMITED != 0 {
                    let sink = st & SINK != 0;
                    (
                        if sink { -sink_limit } else { source_limit },
                        Some((out, if sink { vneg } else { vpos })),
                    )
                } else {
                    let (hi, lo) = (v[vpos] - drop_hi, v[vneg] + drop_lo);
                    let t = match st & !SINK {
                        HIGH => hi,
                        LOW => lo,
                        _ => gain * (v[inp] - v[inn]) + 0.5 * (hi + lo),
                    };
                    (
                        (t - v[out]) * g,
                        Some((out, if st & SINK != 0 { vneg } else { vpos })),
                    )
                }
            }
            Element::Regulator {
                vin,
                gnd,
                out,
                volts,
                dropout,
                ilimit,
                ..
            } => match states[k] & !IQ_LINEAR {
                OFF => (0.0, None),
                st => {
                    let i = match st {
                        LIMITED => ilimit,
                        DROPOUT => (v[vin] - dropout - v[out]) * g,
                        _ => (volts - (v[out] - v[gnd])) * g,
                    };
                    union_pair(&mut parent, vin, out);
                    union_pair(&mut parent, out, gnd);
                    (i, None)
                }
            },
        };
        currents.push(i);
        if let Some((a, b)) = link {
            if g >= CONNECTED_G {
                let (ra, rb) = (find(&mut parent, a), find(&mut parent, b));
                parent[ra] = rb;
            }
        }
    }
    let src = find(&mut parent, n);
    let mut floating: Vec<bool> = (0..n).map(|i| find(&mut parent, i) != src).collect();
    // Battery-referenced islands: no rail or pin inside, so the node voltages only know each other.
    // Put the first battery's minus at 0 V (a shift changes no branch current) and call it referenced.
    let mut shifted: Vec<usize> = Vec::new();
    for e in elements {
        let Element::Battery { neg, .. } = *e else {
            continue;
        };
        let root = find(&mut parent, neg);
        if root != src && !shifted.contains(&root) {
            shifted.push(root);
            let off = v[neg];
            for i in 0..n {
                if find(&mut parent, i) == root {
                    v[i] -= off;
                    floating[i] = false;
                }
            }
        }
    }
    Ok(Solution {
        voltages: v,
        currents,
        floating,
        iterations,
    })
}
