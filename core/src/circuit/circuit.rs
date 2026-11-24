//! Circuit: board pins + breadboard + components -> nets -> DC solve -> MCU pin levels.
use super::behavior::{kind_of, Kind};
use super::breadboard::{de_breadboards, BreadboardSpec, Hole};
use super::component_loader::ComponentLibrary;
use super::netlist::{
    board_pin_names, Leg, Netlist, NetlistError, NetlistSpec, Node, PinRef, Wire,
};
use super::solver::{solve, Element, SolveError, SolverOptions};
use crate::board::Board;
use crate::mcu::bus::PinBus;
use crate::mcu::Mcu;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap};

/// One component placed on a breadboard: `holes` has one entry per pin, in the component's pin order.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlacedComponent {
    /// Unique instance id.
    pub id: String,
    /// Component name in the `ComponentLibrary`.
    pub component: String,
    pub holes: Vec<(usize, Hole)>,
}

/// Saveable circuit description (the board comes separately).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct CircuitSpec {
    /// Placed breadboards. Old files with bare `Breadboard` entries and index-addressed holes
    /// load as breadboards with id = index.
    #[serde(default, deserialize_with = "de_breadboards")]
    pub breadboards: Vec<BreadboardSpec>,
    #[serde(default)]
    pub wires: Vec<Wire>,
    #[serde(default)]
    pub components: Vec<PlacedComponent>,
}

impl CircuitSpec {
    /// One breadboard with id 0 at the origin (the pre-multi-breadboard shape).
    pub fn single_breadboard(
        bb: &super::breadboard::Breadboard,
        wires: Vec<Wire>,
        components: Vec<PlacedComponent>,
    ) -> Self {
        CircuitSpec {
            breadboards: vec![BreadboardSpec::from_breadboard(0, bb)],
            wires,
            components,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum CircuitError {
    /// Legs of a non-jumper part sit on different breadboards.
    LegsOnDifferentBreadboards(String),
    Netlist(NetlistError),
    UnknownComponent(String),
    DuplicateId(String),
    UnsupportedBehavior {
        id: String,
        reason: String,
    },
    /// Two rails with different voltages share a net.
    ShortCircuit {
        a: String,
        b: String,
    },
    UnknownInstance(String),
}

impl std::fmt::Display for CircuitError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CircuitError::Netlist(e) => write!(f, "{e}"),
            CircuitError::LegsOnDifferentBreadboards(c) => {
                write!(f, "{c}: legs are on different breadboards")
            }
            CircuitError::UnknownComponent(c) => write!(f, "unknown component {c}"),
            CircuitError::DuplicateId(c) => write!(f, "duplicate instance id {c}"),
            CircuitError::UnsupportedBehavior { id, reason } => write!(f, "{id}: {reason}"),
            CircuitError::ShortCircuit { a, b } => write!(f, "short circuit between {a} and {b}"),
            CircuitError::UnknownInstance(c) => write!(f, "unknown instance {c}"),
        }
    }
}
impl std::error::Error for CircuitError {}

impl From<NetlistError> for CircuitError {
    fn from(e: NetlistError) -> Self {
        CircuitError::Netlist(e)
    }
}

/// Result of one DC solve.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CircuitState {
    /// Voltage per netlist net id; `None` = floating or unreferenced.
    pub net_voltages: Vec<Option<f64>>,
    /// Current per component instance in mA (a->b, anode->cathode); jumpers report 0.
    pub component_ma: HashMap<String, f64>,
    /// LED brightness 0..=1 = clamp(I / max_current_ma).
    pub led_brightness: HashMap<String, f64>,
    /// Current each MCU pin sources into the circuit, mA (negative = sinks), by pin name.
    pub mcu_pin_ma: Vec<(String, f64)>,
    /// Pins with |current| above `SolverOptions::overcurrent_ma`.
    pub overcurrent: Vec<String>,
    /// Nets touching a component pin with no conductive path to a source.
    pub floating_nets: Vec<usize>,
    pub iterations: usize,
}

struct Part {
    id: String,
    kind: Kind,
    nets: Vec<usize>,
    pressed: bool,
    /// Potentiometer wiper, 0..=1.
    position: f64,
}

struct McuPin {
    name: String,
    index: u8,
    analog: bool,
    net: usize,
}

pub struct Circuit {
    netlist: Netlist,
    class: Vec<usize>,
    parts: Vec<Part>,
    pins: Vec<McuPin>,
    rails: Vec<(usize, f64)>,
    opts: SolverOptions,
    dirty: bool,
    last_version: Option<u64>,
    state: Option<CircuitState>,
}

fn find(p: &mut [usize], mut i: usize) -> usize {
    while p[i] != i {
        p[i] = p[p[i]];
        i = p[i];
    }
    i
}

impl Circuit {
    pub fn build(
        board: &Board,
        lib: &ComponentLibrary,
        spec: &CircuitSpec,
    ) -> Result<Circuit, CircuitError> {
        Self::build_with(board, lib, spec, SolverOptions::default())
    }

    pub fn build_with(
        board: &Board,
        lib: &ComponentLibrary,
        spec: &CircuitSpec,
        opts: SolverOptions,
    ) -> Result<Circuit, CircuitError> {
        let mut ns = NetlistSpec {
            breadboards: spec.breadboards.clone(),
            board_pins: Vec::new(),
            wires: spec.wires.clone(),
            legs: Vec::new(),
        };
        for p in board_pin_names(board) {
            if !ns.board_pins.contains(&p) {
                ns.board_pins.push(p);
            }
        }
        let mut ids = BTreeSet::new();
        let mut kinds = Vec::new();
        for pc in &spec.components {
            if !ids.insert(pc.id.clone()) {
                return Err(CircuitError::DuplicateId(pc.id.clone()));
            }
            let comp = lib
                .get(&pc.component)
                .ok_or_else(|| CircuitError::UnknownComponent(pc.component.clone()))?;
            let kind = kind_of(comp).map_err(|reason| CircuitError::UnsupportedBehavior {
                id: pc.id.clone(),
                reason,
            })?;
            if comp.pins.len() != pc.holes.len() {
                return Err(NetlistError::WrongLegCount {
                    expected: comp.pins.len(),
                    got: pc.holes.len(),
                }
                .into());
            }
            if !matches!(kind, Kind::Jumper) && pc.holes.iter().any(|h| h.0 != pc.holes[0].0) {
                return Err(CircuitError::LegsOnDifferentBreadboards(pc.id.clone()));
            }
            for (p, (bb, hole)) in comp.pins.iter().zip(&pc.holes) {
                ns.legs.push(Leg {
                    pin: PinRef::new(&pc.id, &p.name),
                    breadboard: *bb,
                    hole: *hole,
                });
            }
            kinds.push((pc, comp, kind));
        }
        let netlist = ns.build()?;
        let nets = netlist.nets();
        let mut node_net: HashMap<Node, usize> = HashMap::new();
        for n in &nets {
            for m in &n.members {
                node_net.insert(m.clone(), n.id);
            }
        }
        let mut class: Vec<usize> = (0..nets.len()).collect();
        let mut parts = Vec::new();
        for (pc, comp, kind) in kinds {
            let pnets: Vec<usize> = comp
                .pins
                .iter()
                .map(|p| node_net[&Node::Pin(PinRef::new(&pc.id, &p.name))])
                .collect();
            for (i, j) in kind.merged_pins() {
                let (a, b) = (find(&mut class, pnets[i]), find(&mut class, pnets[j]));
                class[a] = b;
            }
            parts.push(Part {
                id: pc.id.clone(),
                kind,
                nets: pnets,
                pressed: false,
                position: 0.5,
            });
        }
        let mut rails = Vec::new();
        for (name, v) in [
            ("GND", 0.0),
            ("5V", opts.vcc),
            ("3V3", opts.v3v3),
            ("VIN", opts.vin),
            ("IOREF", opts.ioref),
        ] {
            if let Some(&n) = node_net.get(&Node::BoardPin(name.into())) {
                rails.push((name, n, v));
            }
        }
        for (i, a) in rails.iter().enumerate() {
            for b in &rails[i + 1..] {
                if find(&mut class, a.1) == find(&mut class, b.1) && (a.2 - b.2).abs() > 1e-9 {
                    return Err(CircuitError::ShortCircuit {
                        a: a.0.into(),
                        b: b.0.into(),
                    });
                }
            }
        }
        let mut pins = Vec::new();
        for p in &board.pins {
            if let (Some(&net), Ok(index)) = (
                node_net.get(&Node::BoardPin(p.name.clone())),
                u8::try_from(p.digital),
            ) {
                pins.push(McuPin {
                    name: p.name.clone(),
                    index,
                    analog: p.analog.is_some(),
                    net,
                });
            }
        }
        let class = (0..class.len()).map(|i| find(&mut class, i)).collect();
        Ok(Circuit {
            netlist,
            class,
            parts,
            pins,
            rails: rails.into_iter().map(|(_, n, v)| (n, v)).collect(),
            opts,
            dirty: true,
            last_version: None,
            state: None,
        })
    }

    pub fn netlist(&self) -> &Netlist {
        &self.netlist
    }

    pub fn options(&self) -> &SolverOptions {
        &self.opts
    }

    /// Last computed state, if any.
    pub fn state(&self) -> Option<&CircuitState> {
        self.state.as_ref()
    }

    /// Press or release a pushbutton instance; the next `update` re-solves.
    pub fn set_pressed(&mut self, id: &str, pressed: bool) -> Result<(), CircuitError> {
        let p = self
            .parts
            .iter_mut()
            .find(|p| p.id == id && matches!(p.kind, Kind::Button { .. }))
            .ok_or_else(|| CircuitError::UnknownInstance(id.into()))?;
        if p.pressed != pressed {
            p.pressed = pressed;
            self.dirty = true;
        }
        Ok(())
    }

    /// Set a potentiometer wiper (0 = at pin a, 1 = at pin b, clamped); the next `update` re-solves.
    pub fn set_position(&mut self, id: &str, position: f64) -> Result<(), CircuitError> {
        let p = self
            .parts
            .iter_mut()
            .find(|p| p.id == id && matches!(p.kind, Kind::Pot { .. }))
            .ok_or_else(|| CircuitError::UnknownInstance(id.into()))?;
        let position = if position.is_finite() {
            position.clamp(0.0, 1.0)
        } else {
            0.5
        };
        if p.position != position {
            p.position = position;
            self.dirty = true;
        }
        Ok(())
    }

    /// Voltage of a node (e.g. a board pin) in a state.
    pub fn voltage(&self, state: &CircuitState, node: &Node) -> Option<f64> {
        let net = self.netlist.net_of(node)?;
        state.net_voltages.get(net).copied().flatten()
    }

    /// Solve the DC circuit for the current pin drive state of `pins`. Does not touch `pins`.
    pub fn solve(&self, pins: &PinBus) -> Result<CircuitState, SolveError> {
        let o = &self.opts;
        let mut dense: HashMap<usize, usize> = HashMap::new();
        let mut uses: HashMap<usize, usize> = HashMap::new();
        for p in &self.parts {
            for &n in &p.nets {
                *uses.entry(self.class[n]).or_default() += 1;
            }
        }
        for &(n, _) in &self.rails {
            *uses.entry(self.class[n]).or_default() += 1;
        }
        for p in &self.pins {
            *uses.entry(self.class[p.net]).or_default() += 1;
        }
        let mut node = |class: usize| -> usize {
            let next = dense.len();
            *dense.entry(class).or_insert(next)
        };
        let fixed: Vec<(usize, f64)> = self
            .rails
            .iter()
            .map(|&(n, v)| (node(self.class[n]), v))
            .collect();
        enum Tag {
            Part(usize),
            Pin(usize),
            Skip,
        }
        let mut elements: Vec<Element> = Vec::new();
        let mut tags: Vec<Tag> = Vec::new();
        for (i, p) in self.parts.iter().enumerate() {
            let ns: Vec<usize> = p.nets.iter().map(|&n| node(self.class[n])).collect();
            for (k, e) in p
                .kind
                .elements(&ns, p.pressed, p.position, o)
                .into_iter()
                .enumerate()
            {
                elements.push(e);
                // A potentiometer reports the a-wiper segment only.
                tags.push(if k == 0 { Tag::Part(i) } else { Tag::Skip });
            }
        }
        for (i, p) in self.pins.iter().enumerate() {
            let Some(pin) = pins.pin(p.index) else {
                continue;
            };
            if uses.get(&self.class[p.net]).copied().unwrap_or(0) < 2 {
                continue;
            }
            let (volts, ohm) = if pin.output {
                (
                    if pins.read_pin(p.index) { o.vcc } else { 0.0 },
                    o.pin_out_ohm,
                )
            } else if pin.pullup {
                (o.vcc, o.pullup_ohm)
            } else {
                (0.0, o.hiz_ohm)
            };
            elements.push(Element::Thevenin {
                node: node(self.class[p.net]),
                volts,
                ohm,
            });
            tags.push(Tag::Pin(i));
        }
        let sol = solve(dense.len(), &fixed, &elements, o)?;
        let mut st = CircuitState {
            net_voltages: vec![None; self.class.len()],
            iterations: sol.iterations,
            ..Default::default()
        };
        for (net, v) in st.net_voltages.iter_mut().enumerate() {
            if let Some(&d) = dense.get(&self.class[net]) {
                if !sol.floating[d] {
                    *v = Some(sol.voltages[d]);
                }
            }
        }
        for p in &self.parts {
            if matches!(p.kind, Kind::Jumper) {
                st.component_ma.insert(p.id.clone(), 0.0);
            }
            for &n in &p.nets {
                if let Some(&d) = dense.get(&self.class[n]) {
                    if sol.floating[d] {
                        st.floating_nets.push(n);
                    }
                }
            }
        }
        st.floating_nets.sort_unstable();
        st.floating_nets.dedup();
        for (tag, &amps) in tags.iter().zip(&sol.currents) {
            let ma = amps * 1e3;
            match *tag {
                Tag::Part(i) => {
                    let p = &self.parts[i];
                    st.component_ma.insert(p.id.clone(), ma);
                    if let Kind::Led { max_ma, .. } = p.kind {
                        let b = if max_ma > 0.0 { ma / max_ma } else { 0.0 };
                        st.led_brightness.insert(p.id.clone(), b.clamp(0.0, 1.0));
                    }
                }
                Tag::Skip => {}
                Tag::Pin(i) => {
                    let name = self.pins[i].name.clone();
                    if ma.abs() > o.overcurrent_ma {
                        st.overcurrent.push(name.clone());
                    }
                    st.mcu_pin_ma.push((name, ma));
                }
            }
        }
        Ok(st)
    }

    /// Re-solve if `pins` changed since the last call (or a button moved) and push input
    /// levels back: digital with hysteresis (>= 0.6 VCC high, <= 0.3 VCC low, else unchanged),
    /// analog volts on analog-capable pins. Returns whether a solve ran.
    ///
    /// Feedback limit: the solve sees the pin state of this call; levels it pushes are
    /// seen by the CPU from its next instruction on (one-step lag). Pin inputs never
    /// change the circuit's own drive, so no iteration between circuit and MCU is needed.
    pub fn update(&mut self, pins: &mut PinBus) -> Result<bool, SolveError> {
        if !self.dirty && self.last_version == Some(pins.version()) {
            return Ok(false);
        }
        let st = self.solve(pins)?;
        for p in &self.pins {
            let Some(pin) = pins.pin(p.index).copied() else {
                continue;
            };
            if pin.output {
                continue;
            }
            let v = st.net_voltages.get(p.net).copied().flatten();
            let level = match v {
                None => None,
                Some(v) if v >= 0.6 * self.opts.vcc => Some(true),
                Some(v) if v <= 0.3 * self.opts.vcc => Some(false),
                Some(_) => pin.external,
            };
            pins.set_external(p.index, level);
            if p.analog {
                pins.set_external_analog(p.index, v.unwrap_or(0.0) as f32);
            }
        }
        self.last_version = Some(pins.version());
        self.dirty = false;
        self.state = Some(st);
        Ok(true)
    }

    /// `update` on an MCU's pin bus.
    pub fn update_mcu(&mut self, mcu: &Mcu) -> Result<bool, SolveError> {
        mcu.with_pins(|p| self.update(p))
    }
}
