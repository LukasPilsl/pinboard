//! Small DC solver: nodal analysis (dense Gaussian elimination, partial pivoting) with
//! piecewise-linear LED states. Pure f64, no panics on any input.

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
    // Validate elements once: (conductance, voltage parameter).
    let mut gs = Vec::with_capacity(elements.len());
    for e in elements {
        let (nodes, g, extra) = match e {
            Element::Resistor { a, b, ohm } => ([*a, *b], cond(*ohm)?, 0.0),
            Element::Led {
                anode,
                cathode,
                vf,
                rs,
            } => (
                [*anode, *cathode],
                cond(*rs)?,
                finite(*vf, "forward voltage")?,
            ),
            Element::Thevenin { node, volts, ohm } => (
                [*node, *node],
                cond(*ohm)?,
                finite(*volts, "source voltage")?,
            ),
            Element::Unstable { a, b } => ([*a, *b], 1.0, 0.0),
        };
        if nodes.iter().any(|&x| x >= n) {
            return Err(SolveError::InvalidValue("node index out of range".into()));
        }
        gs.push((g, extra));
    }
    let mut idx = vec![0usize; n];
    let mut m = 0;
    for i in 0..n {
        if known[i].is_none() {
            idx[i] = m;
            m += 1;
        }
    }
    let mut states = vec![false; elements.len()];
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
            let (g, extra) = gs[k];
            match *e {
                Element::Resistor { a, b, .. } => sys.branch(a, b, g, 0.0),
                Element::Led {
                    anode, cathode, vf, ..
                } => {
                    if states[k] {
                        sys.branch(anode, cathode, g, -g * vf);
                    } else {
                        sys.branch(anode, cathode, LEAK, 0.0);
                    }
                }
                Element::Thevenin { node, .. } => {
                    sys.entry(node, node, g);
                    if known[node].is_none() {
                        sys.rhs[idx[node]] += g * extra;
                    }
                }
                Element::Unstable { a, b } => {
                    sys.branch(a, b, if states[k] { 1.0 } else { 1e-3 }, 0.0)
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
                Element::Led {
                    anode, cathode, vf, ..
                } => v[anode] - v[cathode] > vf,
                Element::Unstable { .. } => !states[k],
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
        let (g, extra) = gs[k];
        let (i, link) = match *e {
            Element::Resistor { a, b, .. } => ((v[a] - v[b]) * g, Some((a, b))),
            Element::Led {
                anode, cathode, vf, ..
            } => {
                let d = v[anode] - v[cathode];
                if states[k] {
                    ((d - vf) * g, Some((anode, cathode)))
                } else {
                    (d * LEAK, None)
                }
            }
            Element::Thevenin { node, .. } => ((extra - v[node]) * g, Some((node, n))),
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
    let floating = (0..n).map(|i| find(&mut parent, i) != src).collect();
    Ok(Solution {
        voltages: v,
        currents,
        floating,
        iterations,
    })
}
