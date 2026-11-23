//! App-side project model: what is on the canvas. Serializable; egui-independent.
//! Placement (components, wires) is added by pushing to `components` / `wires`; the canvas
//! and the core spec conversion already read them.
use crate::placement::{self, PlaceError};
use crate::state::BOARDS;
use pinboard_core::board::Board;
use pinboard_core::circuit::breadboard::{Breadboard, Hole};
use pinboard_core::circuit::circuit::{Circuit, CircuitSpec, PlacedComponent};
use pinboard_core::circuit::component::{Behavior, Component, LedColor};
use pinboard_core::circuit::component_loader::ComponentLibrary;
use pinboard_core::circuit::grid::{GridError, GridPos, Workspace, PITCH_MM};
use pinboard_core::circuit::netlist::{Node, PinRef, Wire};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::sync::atomic::{AtomicU64, Ordering};

/// Project files above this size are refused on load.
pub const MAX_FILE_BYTES: u64 = 8 * 1024 * 1024;
/// Projects with more components or wires than this are refused on load.
pub const MAX_ITEMS: usize = 10_000;

/// The pin joined to `pin` inside its part: pushbutton a1-a2 and b1-b2, jumper a-b.
fn internal_partner(b: &Behavior, pin: &str) -> Option<&'static str> {
    match (b, pin) {
        (Behavior::Pushbutton { .. }, "a1") => Some("a2"),
        (Behavior::Pushbutton { .. }, "a2") => Some("a1"),
        (Behavior::Pushbutton { .. }, "b1") => Some("b2"),
        (Behavior::Pushbutton { .. }, "b2") => Some("b1"),
        (Behavior::Jumper {}, "a") => Some("b"),
        (Behavior::Jumper {}, "b") => Some("a"),
        _ => None,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum BreadboardKind {
    #[default]
    Full,
    Half,
    FullSplit,
}

impl BreadboardKind {
    pub fn build(self) -> Breadboard {
        match self {
            BreadboardKind::Full => Breadboard::full(),
            BreadboardKind::Half => Breadboard::half(),
            BreadboardKind::FullSplit => Breadboard::full_split(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Rotation {
    #[default]
    R0,
    R90,
    R180,
    R270,
}

impl Rotation {
    /// Next quarter turn clockwise.
    pub fn cw(self) -> Rotation {
        match self {
            Rotation::R0 => Rotation::R90,
            Rotation::R90 => Rotation::R180,
            Rotation::R180 => Rotation::R270,
            Rotation::R270 => Rotation::R0,
        }
    }
}

/// A component placed on the breadboard.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlacedPart {
    /// Unique instance id.
    pub id: String,
    /// Component name in the component library.
    pub component: String,
    /// Breadboard index and hole of the component's pin 0.
    pub origin: (usize, Hole),
    #[serde(default)]
    pub rotation: Rotation,
    /// Per-instance override for resistors (ohms).
    #[serde(default)]
    pub resistance_ohm: Option<f64>,
    /// Per-instance override for LEDs.
    #[serde(default)]
    pub color: Option<LedColor>,
}

impl PlacedPart {
    pub fn new(id: &str, component: &str, anchor: Hole, rotation: Rotation) -> PlacedPart {
        PlacedPart {
            id: id.into(),
            component: component.into(),
            origin: (0, anchor),
            rotation,
            resistance_ohm: None,
            color: None,
        }
    }

    /// Library name and definition for this instance. With overrides the name is a variant
    /// (`resistor@4700ohm`, `led@blue`) and the definition is `Some`; otherwise the base name.
    fn instance(&self, base: &Component) -> Result<(String, Option<Component>), String> {
        let mut c = base.clone();
        let mut tag = None;
        match (&mut c.behavior, self.resistance_ohm, self.color) {
            (Behavior::Resistor { resistance_ohm }, Some(r), _) => {
                *resistance_ohm = r;
                tag = Some(format!("{r}ohm"));
            }
            (
                Behavior::Led {
                    color,
                    forward_voltage_v,
                    ..
                },
                _,
                Some(col),
            ) => {
                *color = col;
                *forward_voltage_v = None;
                tag = Some(format!("{col:?}").to_lowercase());
            }
            _ => {}
        }
        let Some(tag) = tag else {
            return Ok((base.name().to_string(), None));
        };
        let name = format!("{}@{tag}", base.name());
        c.component.name = name.clone();
        c.validate().map_err(|e| e.join("; "))?;
        Ok((name, Some(c)))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ProjectError {
    UnknownComponent { id: String, component: String },
    Placement { id: String, error: PlaceError },
    Param { id: String, message: String },
}

impl std::fmt::Display for ProjectError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ProjectError::UnknownComponent { id, component } => {
                write!(f, "{id}: unknown component {component}")
            }
            ProjectError::Placement { id, error } => write!(f, "{id}: {error}"),
            ProjectError::Param { id, message } => write!(f, "{id}: {message}"),
        }
    }
}
impl std::error::Error for ProjectError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WireError {
    ZeroLength,
    Duplicate,
    /// Only breadboard 0 exists in the UI.
    UnknownBreadboard,
}

impl std::fmt::Display for WireError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            WireError::ZeroLength => "a wire needs two different ends",
            WireError::Duplicate => "that wire already exists",
            WireError::UnknownBreadboard => "no such breadboard",
        })
    }
}
impl std::error::Error for WireError {}

/// What undo restores: parts and wires.
#[derive(Debug, Clone, PartialEq)]
pub struct Edit {
    components: Vec<PlacedPart>,
    wires: Vec<Wire>,
}

/// Snapshot undo/redo stack for placement and wire edits.
#[derive(Debug, Clone, Default)]
pub struct History {
    undo: Vec<Edit>,
    redo: Vec<Edit>,
}

impl History {
    pub const CAP: usize = 100;

    fn snap(p: &Project) -> Edit {
        Edit {
            components: p.components.clone(),
            wires: p.wires.clone(),
        }
    }

    /// Call before changing `p`.
    pub fn record(&mut self, p: &Project) {
        self.undo.push(Self::snap(p));
        if self.undo.len() > Self::CAP {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    pub fn undo(&mut self, p: &mut Project) -> bool {
        let Some(e) = self.undo.pop() else {
            return false;
        };
        self.redo.push(Self::snap(p));
        (p.components, p.wires) = (e.components, e.wires);
        p.touch();
        true
    }

    pub fn redo(&mut self, p: &mut Project) -> bool {
        let Some(e) = self.redo.pop() else {
            return false;
        };
        self.undo.push(Self::snap(p));
        (p.components, p.wires) = (e.components, e.wires);
        p.touch();
        true
    }

    pub fn clear(&mut self) {
        self.undo.clear();
        self.redo.clear();
    }
}

static NEXT_REV: AtomicU64 = AtomicU64::new(1);

/// Change stamp of a project's electrical content. Every new project and every mutation takes a
/// fresh process-wide value, so two different contents never share a stamp. Not serialized and
/// ignored by `PartialEq` (it is bookkeeping, not content).
#[derive(Debug, Clone, Copy)]
pub struct Rev(u64);

impl Default for Rev {
    fn default() -> Self {
        Rev(NEXT_REV.fetch_add(1, Ordering::Relaxed))
    }
}

impl PartialEq for Rev {
    fn eq(&self, _: &Rev) -> bool {
        true
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Project {
    /// Directory name under `boards/`.
    pub board: String,
    pub breadboard: BreadboardKind,
    pub board_origin: GridPos,
    pub breadboard_origin: GridPos,
    pub components: Vec<PlacedPart>,
    pub wires: Vec<Wire>,
    pub hex_path: String,
    #[serde(skip)]
    rev: Rev,
}

impl Default for Project {
    fn default() -> Self {
        Project {
            board: "uno".into(),
            breadboard: BreadboardKind::Full,
            board_origin: GridPos::new(0, 0),
            breadboard_origin: GridPos::new(30, 0),
            components: Vec::new(),
            wires: Vec::new(),
            hex_path: String::new(),
            rev: Rev::default(),
        }
    }
}

// `workspace` and `to_circuit_spec` are used by placement and the emulator wiring (next tasks).
#[allow(dead_code)]
impl Project {
    /// Board at the origin, breadboard to its right with a 2-cell gap.
    pub fn default_for(name: &str, board: &Board) -> Project {
        let w = board.layout.as_ref().map_or(30.0, |l| l.width_mm);
        let cells = (w / PITCH_MM).ceil() as i32 + 2;
        Project {
            board: name.into(),
            breadboard_origin: GridPos::new(cells, 0),
            ..Project::default()
        }
    }

    /// Board and breadboard on the grid; fails on overlap or a board without layout.
    pub fn workspace(&self, board: &Board) -> Result<Workspace, GridError> {
        let mut ws = Workspace::new();
        ws.place_board(self.board_origin, board)?;
        ws.place_breadboard(self.breadboard_origin, &self.breadboard.build())?;
        Ok(ws)
    }

    /// Library with every per-instance variant (resistor value, LED color) added; the names in
    /// `to_circuit_spec` refer to it. Parts that fail to resolve are skipped here and reported
    /// by `to_circuit_spec`.
    pub fn instance_library(&self, base: &ComponentLibrary) -> ComponentLibrary {
        let mut lib = base.clone();
        for v in self.instance_variants(base) {
            lib.insert(v);
        }
        lib
    }

    /// The per-instance variants (`resistor@330ohm`, `led@blue`) the spec refers to.
    pub fn instance_variants(&self, base: &ComponentLibrary) -> Vec<Component> {
        let mut out: Vec<Component> = Vec::new();
        for p in &self.components {
            if let Some(def) = base.get(&p.component) {
                if let Ok((_, Some(v))) = p.instance(def) {
                    if !out.iter().any(|o| o.name() == v.name()) {
                        out.push(v);
                    }
                }
            }
        }
        out
    }

    /// Stamp of the electrical content (parts, wires, breadboard, board). Changes on every
    /// mutation through the methods below and on undo/redo; never on view changes.
    pub fn revision(&self) -> u64 {
        self.rev.0
    }

    /// Mark the content changed. Call after editing public fields directly.
    pub fn touch(&mut self) {
        self.rev = Rev::default();
    }

    /// Append a part (bumps the revision).
    pub fn add_part(&mut self, part: PlacedPart) {
        self.components.push(part);
        self.touch();
    }

    /// Core circuit description: breadboard, wires, and every part with its leg holes.
    /// Part names refer to `instance_library(lib)`.
    pub fn to_circuit_spec(&self, lib: &ComponentLibrary) -> Result<CircuitSpec, ProjectError> {
        let bb = self.breadboard.build();
        let mut occ = placement::Occupancy::new();
        let mut components = Vec::new();
        for p in &self.components {
            let err = |error| ProjectError::Placement {
                id: p.id.clone(),
                error,
            };
            let def = lib
                .get(&p.component)
                .ok_or_else(|| ProjectError::UnknownComponent {
                    id: p.id.clone(),
                    component: p.component.clone(),
                })?;
            if p.origin.0 != 0 {
                return Err(err(PlaceError::NoAnchor));
            }
            let holes = placement::leg_holes(&bb, def, p.origin.1, p.rotation).map_err(err)?;
            for (pin, h) in holes.iter().enumerate() {
                if let Some(by) = occ.insert(*h, p.id.clone()) {
                    return Err(err(PlaceError::Occupied { pin, by }));
                }
            }
            let (name, _) = p.instance(def).map_err(|message| ProjectError::Param {
                id: p.id.clone(),
                message,
            })?;
            components.push(PlacedComponent {
                id: p.id.clone(),
                component: name,
                holes: holes.into_iter().map(|h| (0, h)).collect(),
            });
        }
        Ok(CircuitSpec {
            breadboards: vec![bb],
            wires: self.wires.clone(),
            components,
        })
    }

    /// Warnings for the UI: strip shorts, unconnected legs, anything the circuit rejects.
    pub fn validate(&self, lib: &ComponentLibrary, board: &Board) -> Vec<String> {
        let mut out = Vec::new();
        let bb = self.breadboard.build();
        let none = placement::Occupancy::new();
        for p in &self.components {
            if let Some(def) = lib.get(&p.component) {
                let c = placement::check(&bb, def, p.origin.1, p.rotation, &none, None);
                out.extend(c.warnings.iter().map(|w| format!("{}: {w}", p.id)));
            }
        }
        let spec = match self.to_circuit_spec(lib) {
            Ok(s) => s,
            Err(e) => {
                out.push(e.to_string());
                return out;
            }
        };
        let circuit = match Circuit::build(board, &self.instance_library(lib), &spec) {
            Ok(c) => c,
            Err(e) => {
                out.push(e.to_string());
                return out;
            }
        };
        let nets = circuit.netlist().nets();
        // Pins that reach something: their net has another member or a board source.
        let mut joined: HashSet<(String, String)> = HashSet::new();
        for net in &nets {
            let has_source = net.members.iter().any(|m| matches!(m, Node::BoardPin(_)));
            for m in &net.members {
                if let Node::Pin(r) = m {
                    if has_source || net.members.len() > 1 {
                        joined.insert((r.component.clone(), r.pin.clone()));
                    }
                }
            }
        }
        for net in &nets {
            let pins: Vec<&PinRef> = net
                .members
                .iter()
                .filter_map(|m| match m {
                    Node::Pin(r) => Some(r),
                    _ => None,
                })
                .collect();
            let has_source = net.members.iter().any(|m| matches!(m, Node::BoardPin(_)));
            if pins.len() != 1 || has_source {
                continue;
            }
            let r = pins[0];
            // A pin whose internal partner is connected (pushbutton a2 behind a1) is not floating.
            let partner_connected = self
                .part(&r.component)
                .and_then(|p| lib.get(&p.component))
                .and_then(|d| internal_partner(&d.behavior, &r.pin))
                .is_some_and(|q| joined.contains(&(r.component.clone(), q.to_string())));
            if !partner_connected {
                out.push(format!(
                    "{}: a pin is not connected to anything",
                    r.component
                ));
            }
        }
        out.sort();
        out.dedup();
        out
    }

    /// A free instance id such as `led1`.
    pub fn unique_id(&self, component: &str) -> String {
        (1..)
            .map(|n| format!("{component}{n}"))
            .find(|id| self.components.iter().all(|p| &p.id != id))
            .unwrap_or_default()
    }

    pub fn part(&self, id: &str) -> Option<&PlacedPart> {
        self.components.iter().find(|p| p.id == id)
    }

    /// Mutable access to a part; counts as a mutation (bumps the revision when found).
    pub fn part_mut(&mut self, id: &str) -> Option<&mut PlacedPart> {
        if self.part(id).is_some() {
            self.touch();
        }
        self.components.iter_mut().find(|p| p.id == id)
    }

    pub fn remove_part(&mut self, id: &str) -> bool {
        let n = self.components.len();
        self.components.retain(|p| p.id != id);
        let changed = self.components.len() != n;
        if changed {
            self.touch();
        }
        changed
    }

    /// Whether `add_wire(a, b)` would succeed.
    pub fn check_wire(&self, a: &Node, b: &Node) -> Result<(), WireError> {
        let bad = |n: &Node| matches!(n, Node::Hole { breadboard, .. } if *breadboard != 0);
        if bad(a) || bad(b) {
            return Err(WireError::UnknownBreadboard);
        }
        if a == b {
            return Err(WireError::ZeroLength);
        }
        if self
            .wires
            .iter()
            .any(|w| (&w.a == a && &w.b == b) || (&w.a == b && &w.b == a))
        {
            return Err(WireError::Duplicate);
        }
        Ok(())
    }

    /// Add a wire; rejects zero length and duplicates (either direction).
    pub fn add_wire(&mut self, a: Node, b: Node) -> Result<(), WireError> {
        self.check_wire(&a, &b)?;
        self.wires.push(Wire { a, b });
        self.touch();
        Ok(())
    }

    pub fn remove_wire(&mut self, index: usize) -> Option<Wire> {
        let w = (index < self.wires.len()).then(|| self.wires.remove(index));
        if w.is_some() {
            self.touch();
        }
        w
    }

    /// Writes `<name>.tmp` next to `path`, then renames it over `path`, so a failed or
    /// interrupted save never truncates an existing project. The temp file is removed on error.
    pub fn save(&self, path: &std::path::Path) -> Result<(), String> {
        let shown = path.display().to_string();
        let Some(name) = path.file_name() else {
            return Err(if shown.is_empty() {
                "no file path given".into()
            } else {
                format!("{shown}: not a file path")
            });
        };
        use std::io::Write as _;
        let s = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        let mut tmp_name = name.to_os_string();
        tmp_name.push(".tmp");
        let tmp = path.with_file_name(tmp_name);
        // `create_new` never overwrites a pre-existing file. On that failure the file is not
        // ours, so it is left alone.
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp)
            .map_err(|e| {
                if e.kind() == std::io::ErrorKind::AlreadyExists {
                    format!("{shown}: temp file {} already exists", tmp.display())
                } else {
                    format!("{shown}: {e}")
                }
            })?;
        let fail = |e: std::io::Error| {
            let _ = std::fs::remove_file(&tmp);
            format!("{shown}: {e}")
        };
        let written = file.write_all(s.as_bytes()).and_then(|()| file.sync_all());
        drop(file);
        written.map_err(fail)?;
        std::fs::rename(&tmp, path).map_err(fail)
    }

    /// Reads a project. Files over `MAX_FILE_BYTES` or with more than `MAX_ITEMS` parts or
    /// wires are refused. An unknown board keeps `current_board` and returns a warning.
    pub fn load(
        path: &std::path::Path,
        current_board: &str,
    ) -> Result<(Project, Option<String>), String> {
        let shown = path.display();
        let len = std::fs::metadata(path)
            .map_err(|e| format!("{shown}: {e}"))?
            .len();
        if len > MAX_FILE_BYTES {
            return Err(format!("{shown}: file is larger than 8 MB"));
        }
        let s = std::fs::read_to_string(path).map_err(|e| format!("{shown}: {e}"))?;
        let mut p: Project = serde_json::from_str(&s).map_err(|e| format!("{shown}: {e}"))?;
        if p.components.len() > MAX_ITEMS || p.wires.len() > MAX_ITEMS {
            return Err(format!(
                "{shown}: more than {MAX_ITEMS} components or wires"
            ));
        }
        let warning = if BOARDS.iter().any(|b| b.0 == p.board) {
            None
        } else {
            let w = format!("unknown board '{}'; kept {current_board}", p.board);
            p.board = current_board.to_string();
            Some(w)
        };
        Ok((p, warning))
    }

    pub fn board_origin_mm(&self) -> (f64, f64) {
        self.board_origin.to_mm()
    }
    pub fn breadboard_origin_mm(&self) -> (f64, f64) {
        self.breadboard_origin.to_mm()
    }

    /// Bounding box of board and breadboard in mm: `(min_x, min_y, max_x, max_y)`.
    pub fn bounds_mm(&self, board: Option<&Board>) -> (f64, f64, f64, f64) {
        let bb = self.breadboard.build();
        let (cw, ch) = bb.size_cells();
        let (bx, by) = self.breadboard_origin_mm();
        let (mut x0, mut y0) = (bx, by);
        let (mut x1, mut y1) = (bx + cw as f64 * PITCH_MM, by + ch as f64 * PITCH_MM);
        if let Some(l) = board.and_then(|b| b.layout.as_ref()) {
            let (ox, oy) = self.board_origin_mm();
            x0 = x0.min(ox);
            y0 = y0.min(oy);
            x1 = x1.max(ox + l.width_mm);
            y1 = y1.max(oy + l.height_mm);
        }
        (x0, y0, x1, y1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pinboard_core::circuit::netlist::Node;

    fn load(n: &str) -> Board {
        Board::load(format!(
            "{}/../boards/{n}/board.toml",
            env!("CARGO_MANIFEST_DIR")
        ))
        .unwrap()
    }

    #[test]
    fn default_projects_do_not_overlap() {
        for n in ["uno", "mega2560"] {
            let b = load(n);
            for kind in [
                BreadboardKind::Full,
                BreadboardKind::Half,
                BreadboardKind::FullSplit,
            ] {
                let mut p = Project::default_for(n, &b);
                p.breadboard = kind;
                p.workspace(&b).unwrap();
            }
        }
    }

    #[test]
    fn overlap_is_detected() {
        let b = load("uno");
        let mut p = Project::default_for("uno", &b);
        p.breadboard_origin = GridPos::new(1, 1);
        assert!(p.workspace(&b).is_err());
    }

    #[test]
    fn serde_round_trip() {
        let b = load("uno");
        let mut p = Project::default_for("uno", &b);
        p.breadboard = BreadboardKind::Half;
        p.hex_path = "x.hex".into();
        p.wires.push(Wire {
            a: Node::BoardPin("D13".into()),
            b: Node::Hole {
                breadboard: 0,
                hole: Hole::strip('a', 5),
            },
        });
        p.components.push(PlacedPart {
            id: "led1".into(),
            component: "led".into(),
            origin: (0, Hole::strip('b', 3)),
            rotation: Rotation::R90,
            resistance_ohm: Some(470.0),
            color: Some(LedColor::Blue),
        });
        let s = serde_json::to_string(&p).unwrap();
        assert_eq!(serde_json::from_str::<Project>(&s).unwrap(), p);
        assert_eq!(serde_json::from_str::<Project>("{}").unwrap().board, "uno");
    }

    fn lib() -> ComponentLibrary {
        ComponentLibrary::scan(format!("{}/../components", env!("CARGO_MANIFEST_DIR"))).unwrap()
    }

    fn hole(c: char, r: u32) -> Node {
        Node::Hole {
            breadboard: 0,
            hole: Hole::strip(c, r),
        }
    }

    /// D13 -> wire -> a10; LED b10 (anode) / b11; resistor c11..c15; jumper-wire c15 to GND rail.
    fn led_project() -> Project {
        let b = load("uno");
        let mut p = Project::default_for("uno", &b);
        p.components.push(PlacedPart::new(
            "led1",
            "led",
            Hole::strip('b', 10),
            Rotation::R0,
        ));
        p.components.push(PlacedPart::new(
            "r1",
            "resistor",
            Hole::strip('c', 11),
            Rotation::R0,
        ));
        p.add_wire(Node::BoardPin("D13".into()), hole('a', 10))
            .unwrap();
        p.add_wire(Node::BoardPin("GND".into()), hole('a', 15))
            .unwrap();
        p
    }

    #[test]
    fn spec_for_led_resistor_wires_solves() {
        use pinboard_core::circuit::Circuit;
        use pinboard_core::mcu::PinBus;
        let b = load("uno");
        let l = lib();
        let mut p = led_project();
        p.components[1].resistance_ohm = Some(330.0);
        let spec = p.to_circuit_spec(&l).unwrap();
        assert_eq!(spec.components.len(), 2);
        assert_eq!(spec.components[1].component, "resistor@330ohm");
        assert_eq!(
            spec.components[0].holes,
            [(0, Hole::strip('b', 10)), (0, Hole::strip('b', 11))]
        );
        assert!(p.validate(&l, &b).is_empty(), "{:?}", p.validate(&l, &b));
        let c = Circuit::build(&b, &p.instance_library(&l), &spec).unwrap();
        let d13 = b.pins.iter().find(|q| q.name == "D13").unwrap().digital as u8;
        let mut pins = PinBus::new(70);
        pins.set_mcu(d13, true, true, false);
        let st = c.solve(&pins).unwrap();
        assert!(st.led_brightness["led1"] > 0.1, "{:?}", st.led_brightness);
        pins.set_mcu(d13, true, false, false);
        let st = c.solve(&pins).unwrap();
        assert!(st.led_brightness["led1"] < 0.01);
    }

    #[test]
    fn spec_errors() {
        let l = lib();
        let mut p = led_project();
        p.components[1].origin.1 = Hole::strip('b', 11);
        assert!(matches!(
            p.to_circuit_spec(&l),
            Err(ProjectError::Placement { .. })
        ));
        let mut p = led_project();
        p.components[0].component = "nope".into();
        assert!(matches!(
            p.to_circuit_spec(&l),
            Err(ProjectError::UnknownComponent { .. })
        ));
        let mut p = led_project();
        p.components[1].resistance_ohm = Some(-1.0);
        assert!(matches!(
            p.to_circuit_spec(&l),
            Err(ProjectError::Param { .. })
        ));
    }

    #[test]
    fn validate_reports_floating_and_strip_shorts() {
        let b = load("uno");
        let l = lib();
        let mut p = led_project();
        p.wires.clear();
        let w = p.validate(&l, &b);
        assert!(w.iter().any(|m| m.contains("not connected")), "{w:?}");
        p.components.push(PlacedPart::new(
            "led2",
            "led",
            Hole::strip('b', 30),
            Rotation::R90,
        ));
        assert!(p
            .validate(&l, &b)
            .iter()
            .any(|m| m.contains("share a strip")));
    }

    #[test]
    fn wire_rules() {
        let mut p = Project::default();
        let a = hole('a', 1);
        let b = Node::BoardPin("D2".into());
        assert_eq!(p.add_wire(a.clone(), a.clone()), Err(WireError::ZeroLength));
        p.add_wire(a.clone(), b.clone()).unwrap();
        assert_eq!(p.add_wire(b.clone(), a.clone()), Err(WireError::Duplicate));
        assert_eq!(p.add_wire(a.clone(), a.clone()), Err(WireError::ZeroLength));
        let other = Node::Hole {
            breadboard: 1,
            hole: Hole::strip('a', 1),
        };
        assert_eq!(p.add_wire(a, other), Err(WireError::UnknownBreadboard));
        assert!(p.remove_wire(5).is_none());
        assert!(p.remove_wire(0).is_some() && p.wires.is_empty());
    }

    #[test]
    fn undo_redo_and_cap() {
        let mut p = Project::default();
        let mut h = History::default();
        assert!(!h.undo(&mut p));
        h.record(&p);
        p.components.push(PlacedPart::new(
            "led1",
            "led",
            Hole::strip('a', 1),
            Rotation::R0,
        ));
        h.record(&p);
        p.add_wire(hole('a', 1), hole('a', 2)).unwrap();
        assert!(h.undo(&mut p) && p.wires.is_empty() && p.components.len() == 1);
        assert!(h.undo(&mut p) && p.components.is_empty());
        assert!(h.redo(&mut p) && p.components.len() == 1);
        assert!(h.redo(&mut p) && p.wires.len() == 1);
        assert!(!h.redo(&mut p));
        h.record(&p);
        assert!(!h.redo(&mut p));
        for _ in 0..250 {
            h.record(&p);
        }
        let mut n = 0;
        while h.undo(&mut p) {
            n += 1;
        }
        assert_eq!(n, History::CAP);
    }

    #[test]
    fn old_format_json_loads_and_files_round_trip() {
        let old = r#"{"board":"mega2560","components":[{"id":"led1","component":"led","origin":[0,{"Strip":{"col":"b","row":3}}]}]}"#;
        let p: Project = serde_json::from_str(old).unwrap();
        assert_eq!(p.components[0].rotation, Rotation::R0);
        assert_eq!(p.components[0].color, None);
        assert_eq!(p.breadboard, BreadboardKind::Full);
        let path = std::env::temp_dir().join(format!("pinboard_proj_{}.json", std::process::id()));
        let q = led_project();
        q.save(&path).unwrap();
        let (back, warn) = Project::load(&path, "uno").unwrap();
        let _ = std::fs::remove_file(&path);
        assert_eq!(back, q);
        assert!(warn.is_none());
        assert!(Project::load(std::path::Path::new("/nonexistent/x.json"), "uno").is_err());
    }

    fn scratch_dir(tag: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("pinboard_{tag}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn save_is_atomic_and_leaves_no_temp() {
        let dir = scratch_dir("save");
        let path = dir.join("proj.json");
        let q = led_project();
        q.save(&path).unwrap();
        assert_eq!(Project::load(&path, "uno").unwrap().0, q);
        assert!(!dir.join("proj.json.tmp").exists());

        // Missing directory: error, nothing left behind.
        let missing = dir.join("no_such_dir").join("proj.json");
        assert!(q.save(&missing).is_err());
        assert!(!dir.join("no_such_dir").exists());

        // Empty path is rejected.
        assert!(q.save(std::path::Path::new("")).is_err());

        // Rename fails when the target is a directory: error, temp removed, dir untouched.
        let target = dir.join("is_dir.json");
        std::fs::create_dir(&target).unwrap();
        assert!(q.save(&target).is_err());
        assert!(!dir.join("is_dir.json.tmp").exists());
        assert!(target.is_dir());

        // A directory squatting on the temp name: save fails, old file stays intact.
        q.save(&path).unwrap();
        let tmp_dir = dir.join("proj.json.tmp");
        std::fs::create_dir(&tmp_dir).unwrap();
        assert!(q.save(&path).is_err());
        assert_eq!(Project::load(&path, "uno").unwrap().0, q);
        std::fs::remove_dir(&tmp_dir).unwrap();

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn save_never_overwrites_preexisting_temp_file() {
        let dir = scratch_dir("save_tmp");
        let path = dir.join("proj.json");
        let tmp = dir.join("proj.json.tmp");
        std::fs::write(&tmp, "keep").unwrap();
        assert!(led_project().save(&path).is_err());
        assert_eq!(std::fs::read_to_string(&tmp).unwrap(), "keep");
        assert!(!path.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn load_refuses_oversize_and_warns_on_unknown_board() {
        let dir = scratch_dir("load");
        let big = dir.join("big.json");
        let f = std::fs::File::create(&big).unwrap();
        f.set_len(MAX_FILE_BYTES + 1).unwrap();
        assert!(Project::load(&big, "uno").is_err());

        let mut p = led_project();
        p.board = "nope".into();
        let path = dir.join("unknown.json");
        p.save(&path).unwrap();
        let (back, warn) = Project::load(&path, "mega2560").unwrap();
        assert_eq!(back.board, "mega2560");
        assert!(warn.unwrap().contains("nope"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Pushbutton at e10 (a1 e10, a2 f10, b1 e12, b2 f12); D2 on a10, GND on a12.
    fn button_project() -> Project {
        let b = load("uno");
        let mut p = Project::default_for("uno", &b);
        p.components.push(PlacedPart::new(
            "btn",
            "pushbutton",
            Hole::strip('e', 10),
            Rotation::R0,
        ));
        p.add_wire(Node::BoardPin("D2".into()), hole('a', 10))
            .unwrap();
        p.add_wire(Node::BoardPin("GND".into()), hole('a', 12))
            .unwrap();
        p
    }

    #[test]
    fn pushbutton_reads_high_unpressed_low_pressed() {
        use pinboard_core::circuit::Circuit;
        use pinboard_core::mcu::PinBus;
        let b = load("uno");
        let l = lib();
        let p = button_project();
        // a2/b2 float in the f half but are joined to a1/b1 inside the button: no warning.
        assert!(p.validate(&l, &b).is_empty(), "{:?}", p.validate(&l, &b));
        let spec = p.to_circuit_spec(&l).unwrap();
        let mut c = Circuit::build(&b, &p.instance_library(&l), &spec).unwrap();
        let d2 = b.pins.iter().find(|q| q.name == "D2").unwrap().digital as u8;
        let mut pins = PinBus::new(70);
        // INPUT_PULLUP: output off, pull-up on.
        pins.set_mcu(d2, false, true, true);
        c.update(&mut pins).unwrap();
        assert!(pins.read_pin(d2), "unpressed reads high");
        c.set_pressed("btn", true).unwrap();
        assert!(c.update(&mut pins).unwrap());
        assert!(!pins.read_pin(d2), "pressed reads low");
        c.set_pressed("btn", false).unwrap();
        c.update(&mut pins).unwrap();
        assert!(pins.read_pin(d2), "released reads high again");
    }

    #[test]
    fn bounds_cover_both() {
        let b = load("uno");
        let p = Project::default_for("uno", &b);
        let (x0, y0, x1, y1) = p.bounds_mm(Some(&b));
        assert!(x0 <= 0.0 && y0 <= 0.0 && x1 > 68.58 && y1 >= 53.34);
    }
}
