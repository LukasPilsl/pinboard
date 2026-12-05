//! Circuit: board pins + breadboard + components -> nets -> DC solve -> MCU pin levels.
use super::breadboard::{de_breadboards, BreadboardSpec, Hole};
use super::component_loader::ComponentLibrary;
use super::netlist::{
    board_pin_names, Leg, Netlist, NetlistError, NetlistSpec, Node, PinRef, Wire,
};
use super::part::{self, Inputs, Outputs, PartModel};
use super::solver::{battery_overloaded, solve, Element, SolveError, SolverOptions};
use crate::board::Board;
use crate::mcu::bus::PinBus;
use crate::mcu::Mcu;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap};

/// One component placed on a breadboard: `holes` has one entry per pin, in the component's pin order.
/// A free-standing part (on the canvas ground) has no holes: its pins are standalone nodes.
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
    /// The instance exists but has no such input.
    UnknownInput {
        id: String,
        input: String,
    },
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
            CircuitError::UnknownInput { id, input } => {
                write!(f, "{id} has no input {input}")
            }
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
    /// Brightness 0..=1 of every part with a `brightness` output (LEDs).
    pub led_brightness: HashMap<String, f64>,
    /// Output values per component instance (only parts that have outputs).
    pub part_outputs: HashMap<String, Outputs>,
    /// Current each MCU pin sources into the circuit, mA (negative = sinks), by pin name.
    pub mcu_pin_ma: Vec<(String, f64)>,
    /// Pins with |current| above `SolverOptions::overcurrent_ma`.
    pub overcurrent: Vec<String>,
    /// Nets touching a component pin with no conductive path to a source.
    pub floating_nets: Vec<usize>,
    /// Batteries and supplies whose internal drop exceeds a quarter of their voltage (shorted, or
    /// fighting a stiffer source such as the 5 V rail), by instance id.
    pub overloaded_sources: Vec<String>,
    pub iterations: usize,
    /// Unloaded level (volts) of nets touched by an MCU pin and nothing else (no part, rail or
    /// second pin), as (net class, volts); only pins that drive or pull up appear. Kept apart
    /// from `net_voltages` so the pin feedback of `update` is unchanged; read via
    /// [`Circuit::voltage`].
    lone_pin_volts: Vec<(usize, f64)>,
}

pub(super) struct Part {
    pub(super) id: String,
    pub(super) model: Box<dyn PartModel>,
    pub(super) nets: Vec<usize>,
    pub(super) inputs: Inputs,
    /// K5: the model is a timed part (cached `PartModel::timed_capable`).
    pub(super) timed: bool,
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
    pub(super) parts: Vec<Part>,
    pins: Vec<McuPin>,
    rails: Vec<(usize, f64)>,
    pub(super) opts: SolverOptions,
    pub(super) dirty: bool,
    pub(super) last_version: Option<u64>,
    pub(super) state: Option<CircuitState>,
    /// K5 run-loop state; inert (and never touched) while no timed part is active.
    pub(super) timed: super::timed::TimedState,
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
            free_pins: Vec::new(),
        };
        for p in board_pin_names(board) {
            if !ns.board_pins.contains(&p) {
                ns.board_pins.push(p);
            }
        }
        let mut ids = BTreeSet::new();
        let mut models = Vec::new();
        for pc in &spec.components {
            if !ids.insert(pc.id.clone()) {
                return Err(CircuitError::DuplicateId(pc.id.clone()));
            }
            let comp = lib
                .get(&pc.component)
                .ok_or_else(|| CircuitError::UnknownComponent(pc.component.clone()))?;
            let model = part::parse(comp).map_err(|reason| CircuitError::UnsupportedBehavior {
                id: pc.id.clone(),
                reason,
            })?;
            if pc.holes.is_empty() {
                for p in &comp.pins {
                    ns.free_pins.push(PinRef::new(&pc.id, &p.name));
                }
                models.push((pc, comp, model));
                continue;
            }
            if comp.pins.len() != pc.holes.len() {
                return Err(NetlistError::WrongLegCount {
                    expected: comp.pins.len(),
                    got: pc.holes.len(),
                }
                .into());
            }
            if !model.spans_breadboards() && pc.holes.iter().any(|h| h.0 != pc.holes[0].0) {
                return Err(CircuitError::LegsOnDifferentBreadboards(pc.id.clone()));
            }
            for (p, (bb, hole)) in comp.pins.iter().zip(&pc.holes) {
                ns.legs.push(Leg {
                    pin: PinRef::new(&pc.id, &p.name),
                    breadboard: *bb,
                    hole: *hole,
                });
            }
            models.push((pc, comp, model));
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
        for (pc, comp, mut model) in models {
            model.timed_init(&pc.id);
            let pnets: Vec<usize> = comp
                .pins
                .iter()
                .map(|p| node_net[&Node::Pin(PinRef::new(&pc.id, &p.name))])
                .collect();
            for (i, j) in model.merged_pins() {
                let (a, b) = (find(&mut class, pnets[i]), find(&mut class, pnets[j]));
                class[a] = b;
            }
            let inputs = model
                .inputs()
                .iter()
                .map(|s| (s.name.to_string(), s.default))
                .collect();
            parts.push(Part {
                id: pc.id.clone(),
                timed: model.timed_capable(),
                model,
                nets: pnets,
                inputs,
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
            timed: Default::default(),
        })
        .map(|mut c| {
            c.refresh_timed();
            c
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

    /// Set an input of a placed part (value is coerced into the input's range); the next
    /// `update` re-solves.
    pub fn set_input(&mut self, id: &str, input: &str, value: f64) -> Result<(), CircuitError> {
        let p = self
            .parts
            .iter_mut()
            .find(|p| p.id == id)
            .ok_or_else(|| CircuitError::UnknownInstance(id.into()))?;
        let spec = p
            .model
            .inputs()
            .iter()
            .find(|s| s.name == input)
            .ok_or_else(|| CircuitError::UnknownInput {
                id: id.into(),
                input: input.into(),
            })?;
        let v = spec.sanitize(value);
        if p.inputs.insert(input.to_string(), v) != Some(v) {
            self.dirty = true;
            if p.timed {
                p.model.on_input(input, v, self.timed.clock);
                self.refresh_timed();
            }
        }
        Ok(())
    }

    /// Press or release a pushbutton instance (`pressed` input).
    pub fn set_pressed(&mut self, id: &str, pressed: bool) -> Result<(), CircuitError> {
        self.set_input(id, "pressed", f64::from(u8::from(pressed)))
            .map_err(|_| CircuitError::UnknownInstance(id.into()))
    }

    /// Set a potentiometer wiper (`position` input; 0 = at pin a, 1 = at pin b, clamped).
    pub fn set_position(&mut self, id: &str, position: f64) -> Result<(), CircuitError> {
        self.set_input(id, "position", position)
            .map_err(|_| CircuitError::UnknownInstance(id.into()))
    }

    /// Voltage of a node (e.g. a board pin) in a state.
    pub fn voltage(&self, state: &CircuitState, node: &Node) -> Option<f64> {
        let net = self.netlist.net_of(node)?;
        state.net_voltages.get(net).copied().flatten().or_else(|| {
            let class = *self.class.get(net)?;
            state
                .lone_pin_volts
                .iter()
                .find(|&&(c, _)| c == class)
                .map(|&(_, v)| v)
        })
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
        let mut elements: Vec<Element> = Vec::new();
        // Per part: dense nodes per pin and the index of its first element (reported current).
        let mut part_nodes: Vec<Vec<usize>> = Vec::new();
        let mut first_el: Vec<Option<usize>> = Vec::new();
        let mut el_range: Vec<(usize, usize)> = Vec::new();
        for p in &self.parts {
            let ns: Vec<usize> = p.nets.iter().map(|&n| node(self.class[n])).collect();
            let before = elements.len();
            p.model.stamp(&ns, &p.inputs, o, &mut elements);
            first_el.push((elements.len() > before).then_some(before));
            el_range.push((before, elements.len()));
            part_nodes.push(ns);
        }
        let mut lone: Vec<(usize, f64)> = Vec::new();
        // (element index, MCU pin index)
        let mut pin_els: Vec<(usize, usize)> = Vec::new();
        for (i, p) in self.pins.iter().enumerate() {
            let Some(pin) = pins.pin(p.index) else {
                continue;
            };
            if uses.get(&self.class[p.net]).copied().unwrap_or(0) < 2 {
                // Nothing but this pin touches the net: no load, so a driven pin shows its full
                // level (no drop across the output resistance) and a pull-up shows VCC. A
                // high-impedance input stays open.
                let v = match pins.driven_level(p.index) {
                    Some(l) => Some(if l { o.vcc } else { 0.0 }),
                    None if pin.pullup => Some(o.vcc),
                    None => None,
                };
                if let Some(v) = v {
                    lone.push((self.class[p.net], v));
                }
                continue;
            }
            let (volts, ohm) = if let Some(level) = pins.driven_level(p.index) {
                (if level { o.vcc } else { 0.0 }, o.pin_out_ohm)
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
            pin_els.push((elements.len() - 1, i));
        }
        let sol = solve(dense.len(), &fixed, &elements, o)?;
        let mut st = CircuitState {
            net_voltages: vec![None; self.class.len()],
            iterations: sol.iterations,
            lone_pin_volts: lone,
            ..Default::default()
        };
        for (net, v) in st.net_voltages.iter_mut().enumerate() {
            if let Some(&d) = dense.get(&self.class[net]) {
                if !sol.floating[d] {
                    *v = Some(sol.voltages[d]);
                }
            }
        }
        for (i, p) in self.parts.iter().enumerate() {
            let ma = first_el[i].map_or(0.0, |k| sol.currents[k] * 1e3);
            st.component_ma.insert(p.id.clone(), ma);
            let mut out = Outputs::new();
            p.model.outputs(ma, &part_nodes[i], &sol, &mut out);
            if let Some(&b) = out.get("brightness") {
                st.led_brightness.insert(p.id.clone(), b);
            }
            if !out.is_empty() {
                st.part_outputs.insert(p.id.clone(), out);
            }
            for &n in &p.nets {
                if let Some(&d) = dense.get(&self.class[n]) {
                    if sol.floating[d] {
                        st.floating_nets.push(n);
                    }
                }
            }
        }
        for (i, p) in self.parts.iter().enumerate() {
            let (a, b) = el_range[i];
            if (a..b).any(|k| battery_overloaded(&elements[k], sol.currents[k])) {
                st.overloaded_sources.push(p.id.clone());
            }
        }
        st.floating_nets.sort_unstable();
        st.floating_nets.dedup();
        for &(k, i) in &pin_els {
            let ma = sol.currents[k] * 1e3;
            let name = self.pins[i].name.clone();
            if ma.abs() > o.overcurrent_ma {
                st.overcurrent.push(name.clone());
            }
            st.mcu_pin_ma.push((name, ma));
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
        // Keep the timed clock current on the plain path too (inputs are dated by it).
        self.timed.clock = pins.now();
        if !self.dirty && self.last_version == Some(pins.version()) {
            return Ok(false);
        }
        let st = self.solve(pins)?;
        for p in &self.pins {
            let Some(pin) = pins.pin(p.index).copied() else {
                continue;
            };
            if pins.driven_level(p.index).is_some() {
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
        self.patch_timed_outputs();
        Ok(true)
    }

    /// `update` on an MCU's pin bus.
    pub fn update_mcu(&mut self, mcu: &Mcu) -> Result<bool, SolveError> {
        mcu.with_pins(|p| self.update(p))
    }
}
