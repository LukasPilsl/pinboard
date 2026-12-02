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
            _ => OFF,
        })
        .collect();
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
        for i in 0..m {
            sys.a[i][i] += GMIN;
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
                _ => states[k],
            };
            changed |= new != states[k];
            states[k] = new;
        }
        if !changed {
            break;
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
