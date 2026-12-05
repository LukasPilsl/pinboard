//! App-side project model: what is on the canvas. Serializable; UI-independent.
//! Placement (components, wires) is added by pushing to `components` / `wires`; the canvas
//! and the core spec conversion already read them.
use crate::placement::{self, PlaceError};
use crate::state::BOARDS;
use pinboard_core::board::Board;
use pinboard_core::circuit::breadboard::{
    Breadboard, BreadboardId, BreadboardPreset, BreadboardSpec, Hole,
};
use pinboard_core::circuit::circuit::{Circuit, CircuitSpec, PlacedComponent};
use pinboard_core::circuit::component::{Component, LedColor};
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

/// Breadboard size catalogue (old name of `BreadboardPreset`; serialized names are unchanged).
pub type BreadboardKind = BreadboardPreset;

/// A breadboard on the canvas: id, size preset, origin cell and clockwise quarter turns.
pub type PlacedBreadboard = BreadboardSpec;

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

/// Position of a free-standing part on the canvas ground: world mm of pin 0. The UI snaps it to
/// the 2.54 mm grid; the loader only requires finite values in a sane range.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GroundPos {
    pub x_mm: f64,
    pub y_mm: f64,
}

/// Largest coordinate (mm) accepted for a free-standing part.
pub const MAX_GROUND_MM: f64 = 100_000.0;

/// Origin of a part that stands on the ground: unused, never serialized.
const NO_ORIGIN: (usize, Hole) = (usize::MAX, Hole::Strip { col: 'a', row: 1 });

/// A component placed on the breadboard, or standing on the canvas ground (`ground` set, no
/// `origin` in the file).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "PlacedPartFile")]
pub struct PlacedPart {
    /// Unique instance id.
    pub id: String,
    /// Component name in the component library.
    pub component: String,
    /// Breadboard index and hole of the component's pin 0. Meaningless for a ground part.
    #[serde(skip_serializing_if = "is_ground_origin")]
    pub origin: (usize, Hole),
    #[serde(default)]
    pub rotation: Rotation,
    /// Per-instance override for resistors (ohms).
    #[serde(default)]
    pub resistance_ohm: Option<f64>,
    /// Per-instance override for LEDs.
    #[serde(default)]
    pub color: Option<LedColor>,
    /// Free-standing placement (alternative to `origin`); absent for breadboard parts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ground: Option<GroundPos>,
}

fn is_ground_origin(o: &(usize, Hole)) -> bool {
    *o == NO_ORIGIN
}

/// Serde shape of a part: `origin` xor `ground`.
#[derive(Deserialize)]
struct PlacedPartFile {
    id: String,
    component: String,
    origin: Option<(usize, Hole)>,
    #[serde(default)]
    rotation: Rotation,
    #[serde(default)]
    resistance_ohm: Option<f64>,
    #[serde(default)]
    color: Option<LedColor>,
    #[serde(default)]
    ground: Option<GroundPos>,
}

impl TryFrom<PlacedPartFile> for PlacedPart {
    type Error = String;
    fn try_from(f: PlacedPartFile) -> Result<PlacedPart, String> {
        let origin = match (f.origin, &f.ground) {
            (Some(_), Some(_)) => {
                return Err(format!(
                    "part '{}' has both `origin` and `ground`; use exactly one",
                    f.id
                ))
            }
            (None, None) => {
                return Err(format!(
                    "part '{}' needs an `origin` (breadboard hole) or a `ground` position",
                    f.id
                ))
            }
            (Some(o), None) => o,
            (None, Some(g)) => {
                for (name, v) in [("x_mm", g.x_mm), ("y_mm", g.y_mm)] {
                    if !v.is_finite() || v.abs() > MAX_GROUND_MM {
                        return Err(format!(
                            "part '{}': ground {name} must be a finite number within +-{MAX_GROUND_MM} mm, got {v}",
                            f.id
                        ));
                    }
                }
                NO_ORIGIN
            }
        };
        Ok(PlacedPart {
            id: f.id,
            component: f.component,
            origin,
            rotation: f.rotation,
            resistance_ohm: f.resistance_ohm,
            color: f.color,
            ground: f.ground,
        })
    }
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
            ground: None,
        }
    }

    /// A free-standing part with pin 0 at world (`x_mm`, `y_mm`).
    pub fn on_ground(
        id: &str,
        component: &str,
        x_mm: f64,
        y_mm: f64,
        rotation: Rotation,
    ) -> PlacedPart {
        PlacedPart {
            origin: NO_ORIGIN,
            ground: Some(GroundPos { x_mm, y_mm }),
            ..PlacedPart::new(id, component, Hole::Strip { col: 'a', row: 1 }, rotation)
        }
    }

    /// True for a part standing on the canvas ground (no breadboard holes).
    pub fn is_ground(&self) -> bool {
        self.ground.is_some()
    }

    /// Library name and definition for this instance. With overrides the name is a variant
    /// (`resistor@4700ohm`, `led@blue`) and the definition is `Some`; otherwise the base name.
    fn instance(&self, base: &Component) -> Result<(String, Option<Component>), String> {
        let mut c = base.clone();
        let mut tag = None;
        match (
            c.behavior.type_name.as_str(),
            self.resistance_ohm,
            self.color,
        ) {
            ("resistor", Some(r), _) => {
                c.behavior.set_f64("resistance_ohm", r);
                tag = Some(format!("{r}ohm"));
            }
            ("led", _, Some(col)) => {
                let name = format!("{col:?}").to_lowercase();
                c.behavior.set_str("color", &name);
                c.behavior.remove("forward_voltage_v");
                tag = Some(name);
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
    /// The wire names a breadboard id the project does not have.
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

/// Jumper wire colors offered in the properties (red, orange, yellow, green, blue, purple,
/// white, black).
pub const WIRE_COLORS: [(&str, (u8, u8, u8)); 8] = [
    ("Red", (220, 60, 60)),
    ("Orange", (240, 140, 30)),
    ("Yellow", (230, 200, 40)),
    ("Green", (60, 160, 70)),
    ("Blue", (60, 110, 220)),
    ("Purple", (150, 80, 200)),
    ("White", (235, 235, 235)),
    ("Black", (40, 40, 40)),
];

/// The color chosen for the wire between `a` and `b` (either order).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WireColor {
    pub a: Node,
    pub b: Node,
    pub color: u8,
}

/// What undo restores: breadboards, parts and wires.
#[derive(Debug, Clone, PartialEq)]
pub struct Edit {
    breadboards: Vec<PlacedBreadboard>,
    components: Vec<PlacedPart>,
    wires: Vec<Wire>,
    wire_colors: Vec<WireColor>,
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
            breadboards: p.breadboards.clone(),
            components: p.components.clone(),
            wires: p.wires.clone(),
            wire_colors: p.wire_colors.clone(),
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
        (p.breadboards, p.components, p.wires, p.wire_colors) =
            (e.breadboards, e.components, e.wires, e.wire_colors);
        p.touch();
        true
    }

    pub fn redo(&mut self, p: &mut Project) -> bool {
        let Some(e) = self.redo.pop() else {
            return false;
        };
        self.undo.push(Self::snap(p));
        (p.breadboards, p.components, p.wires, p.wire_colors) =
            (e.breadboards, e.components, e.wires, e.wire_colors);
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

/// Project file. Old files (one `breadboard` preset plus `breadboard_origin`) load as a single
/// breadboard with id 0, which is what their parts and wires already reference.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(from = "ProjectFile")]
pub struct Project {
    /// Directory name under `boards/`.
    pub board: String,
    /// Breadboards, each with a unique id; parts and wires refer to them by id.
    pub breadboards: Vec<PlacedBreadboard>,
    pub board_origin: GridPos,
    pub components: Vec<PlacedPart>,
    pub wires: Vec<Wire>,
    /// Chosen jumper colors (index into `WIRE_COLORS`), keyed by wire endpoints.
    #[serde(default)]
    pub wire_colors: Vec<WireColor>,
    pub hex_path: String,
    /// Editor-only extras (wire routing and ids). Opaque to the engine; round-tripped as is.
    #[serde(default, skip_serializing_if = "serde_json::Value::is_null")]
    pub ui: serde_json::Value,
    #[serde(skip)]
    rev: Rev,
}

/// Serde shape accepting both the current and the old single-breadboard layout.
#[derive(Deserialize)]
#[serde(default)]
struct ProjectFile {
    board: String,
    breadboards: Option<Vec<PlacedBreadboard>>,
    breadboard: Option<BreadboardKind>,
    board_origin: GridPos,
    breadboard_origin: Option<GridPos>,
    components: Vec<PlacedPart>,
    wires: Vec<Wire>,
    wire_colors: Vec<WireColor>,
    hex_path: String,
    ui: serde_json::Value,
}

impl Default for ProjectFile {
    fn default() -> Self {
        let d = Project::default();
        ProjectFile {
            board: d.board,
            breadboards: None,
            breadboard: None,
            board_origin: d.board_origin,
            breadboard_origin: None,
            components: Vec::new(),
            wires: Vec::new(),
            wire_colors: Vec::new(),
            hex_path: String::new(),
            ui: serde_json::Value::Null,
        }
    }
}

impl From<ProjectFile> for Project {
    fn from(f: ProjectFile) -> Project {
        let breadboards = f.breadboards.unwrap_or_else(|| {
            let origin = f.breadboard_origin.unwrap_or(GridPos::new(30, 0));
            vec![PlacedBreadboard::new(0, f.breadboard.unwrap_or_default()).at(origin, 0)]
        });
        Project {
            board: f.board,
            breadboards,
            board_origin: f.board_origin,
            components: f.components,
            wires: f.wires,
            wire_colors: f.wire_colors,
            hex_path: f.hex_path,
            ui: f.ui,
            rev: Rev::default(),
        }
    }
}

impl Default for Project {
    fn default() -> Self {
        Project {
            board: "uno".into(),
            breadboards: vec![
                PlacedBreadboard::new(0, BreadboardKind::Full).at(GridPos::new(30, 0), 0)
            ],
            board_origin: GridPos::new(0, 0),
            components: Vec::new(),
            wires: Vec::new(),
            wire_colors: Vec::new(),
            hex_path: String::new(),
            ui: serde_json::Value::Null,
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
            breadboards: vec![
                PlacedBreadboard::new(0, BreadboardKind::Full).at(GridPos::new(cells, 0), 0)
            ],
            ..Project::default()
        }
    }

    /// Board and breadboard on the grid; fails on overlap or a board without layout.
    pub fn workspace(&self, board: &Board) -> Result<Workspace, GridError> {
        let mut ws = Workspace::new();
        ws.place_board(self.board_origin, board)?;
        for bb in &self.breadboards {
            ws.place_spec(bb.clone())?;
        }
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
        let mut occ: std::collections::HashMap<(usize, Hole), String> =
            std::collections::HashMap::new();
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
            if p.is_ground() {
                let (name, _) = p.instance(def).map_err(|message| ProjectError::Param {
                    id: p.id.clone(),
                    message,
                })?;
                components.push(PlacedComponent {
                    id: p.id.clone(),
                    component: name,
                    holes: Vec::new(),
                });
                continue;
            }
            let bb = self
                .breadboard(p.origin.0)
                .ok_or_else(|| err(PlaceError::NoAnchor))?
                .build();
            let holes = placement::leg_holes(&bb, def, p.origin.1, p.rotation).map_err(err)?;
            for (pin, h) in holes.iter().enumerate() {
                if let Some(by) = occ.insert((p.origin.0, *h), p.id.clone()) {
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
                holes: holes.into_iter().map(|h| (p.origin.0, h)).collect(),
            });
        }
        Ok(CircuitSpec {
            breadboards: self.breadboards.clone(),
            wires: self.wires.clone(),
            components,
        })
    }

    /// Warnings for the UI: strip shorts, unconnected legs, anything the circuit rejects.
    pub fn validate(&self, lib: &ComponentLibrary, board: &Board) -> Vec<String> {
        let mut out = Vec::new();
        let none = placement::Occupancy::new();
        for p in &self.components {
            if p.is_ground() {
                continue;
            }
            let Some(bb) = self.breadboard(p.origin.0).map(|b| b.build()) else {
                continue;
            };
            if let Some(def) = lib.get(&p.component) {
                let c = placement::check(p.origin.0, &bb, def, p.origin.1, p.rotation, &none, None);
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
                .and_then(|d| d.internal_partner(&r.pin))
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
        let bad = |n: &Node| matches!(n, Node::Hole { breadboard, .. } if self.breadboard(*breadboard).is_none());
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
            self.prune_wire_colors();
            self.touch();
        }
        w
    }

    /// Index into `WIRE_COLORS` for wire `index`: the chosen one, else a default by position.
    pub fn wire_color(&self, index: usize) -> usize {
        let Some(w) = self.wires.get(index) else {
            return 0;
        };
        self.wire_colors
            .iter()
            .find(|c| (c.a == w.a && c.b == w.b) || (c.a == w.b && c.b == w.a))
            .map_or(index % WIRE_COLORS.len(), |c| {
                (c.color as usize).min(WIRE_COLORS.len() - 1)
            })
    }

    /// Choose the color of wire `index` (bumps the revision).
    pub fn set_wire_color(&mut self, index: usize, color: usize) {
        let Some(w) = self.wires.get(index).cloned() else {
            return;
        };
        let color = color.min(WIRE_COLORS.len() - 1) as u8;
        self.wire_colors
            .retain(|c| !((c.a == w.a && c.b == w.b) || (c.a == w.b && c.b == w.a)));
        self.wire_colors.push(WireColor {
            a: w.a,
            b: w.b,
            color,
        });
        self.touch();
    }

    /// Drop color entries whose wire no longer exists.
    fn prune_wire_colors(&mut self) {
        let wires = &self.wires;
        self.wire_colors.retain(|c| {
            wires
                .iter()
                .any(|w| (c.a == w.a && c.b == w.b) || (c.a == w.b && c.b == w.a))
        });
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
    /// Origin (mm) of the first breadboard, or the board origin if there is none.
    pub fn breadboard_origin_mm(&self) -> (f64, f64) {
        self.breadboards
            .first()
            .map_or(self.board_origin, |b| b.origin_cell)
            .to_mm()
    }

    /// Breadboard with this id (the value stored in `Node::Hole::breadboard` and part origins).
    pub fn breadboard(&self, id: usize) -> Option<&PlacedBreadboard> {
        self.breadboards.iter().find(|b| b.id.index() == id)
    }

    /// Model of the first breadboard (full-size default when the project has none).
    pub fn primary_breadboard(&self) -> Breadboard {
        self.breadboards
            .first()
            .map_or_else(Breadboard::full, |b| b.build())
    }

    /// Unused breadboard id above all existing ones.
    pub fn next_breadboard_id(&self) -> BreadboardId {
        BreadboardId(
            self.breadboards
                .iter()
                .map(|b| b.id.0.saturating_add(1))
                .max()
                .unwrap_or(0),
        )
    }

    /// Add a breadboard (bumps the revision); fails on overlap with the board or another
    /// breadboard.
    pub fn add_breadboard(
        &mut self,
        board: &Board,
        preset: BreadboardPreset,
        origin: GridPos,
        rotation: u8,
    ) -> Result<BreadboardId, GridError> {
        let id = self.next_breadboard_id();
        let spec = PlacedBreadboard::new(id.0, preset).at(origin, rotation);
        let mut trial = self.clone();
        trial.breadboards.push(spec.clone());
        trial.workspace(board)?;
        self.breadboards.push(spec);
        self.touch();
        Ok(id)
    }

    /// Remove a breadboard with every part and wire that touches it.
    pub fn remove_breadboard(&mut self, id: BreadboardId) -> bool {
        let n = self.breadboards.len();
        self.breadboards.retain(|b| b.id != id);
        if self.breadboards.len() == n {
            return false;
        }
        let on = |bb: usize| bb == id.index();
        self.components.retain(|p| p.is_ground() || !on(p.origin.0));
        self.wires.retain(|w| {
            ![&w.a, &w.b]
                .iter()
                .any(|n| matches!(n, Node::Hole { breadboard, .. } if on(*breadboard)))
        });
        self.prune_wire_colors();
        self.touch();
        true
    }

    /// Whether `spec` fits the workspace: no overlap with the board or any other breadboard
    /// (touching is fine). `ignore` is the breadboard being moved.
    pub fn check_breadboard(
        &self,
        board: &Board,
        spec: &PlacedBreadboard,
        ignore: Option<BreadboardId>,
    ) -> Result<(), GridError> {
        let mut ws = Workspace::new();
        ws.place_board(self.board_origin, board)?;
        ws.breadboards = self.breadboards.clone();
        ws.check_spec(spec, ignore)
    }

    /// Move and/or rotate breadboard `id` (bumps the revision); refuses overlap.
    pub fn set_breadboard_pose(
        &mut self,
        board: &Board,
        id: BreadboardId,
        origin: GridPos,
        rotation: u8,
    ) -> Result<(), GridError> {
        let Some(cur) = self.breadboards.iter().find(|b| b.id == id).cloned() else {
            return Ok(());
        };
        let next = cur.clone().at(origin, rotation);
        if next == cur {
            return Ok(());
        }
        self.check_breadboard(board, &next, Some(id))?;
        if let Some(b) = self.breadboards.iter_mut().find(|b| b.id == id) {
            *b = next;
        }
        self.touch();
        Ok(())
    }

    /// Position of hole `hole` of breadboard `id` in mm.
    pub fn hole_pos_mm(&self, id: usize, hole: Hole) -> Option<(f64, f64)> {
        self.breadboard(id)?.hole_mm(hole)
    }

    /// Breadboard whose (rotated) outline contains `mm`; the topmost (last) wins.
    pub fn breadboard_at_mm(&self, mm: (f64, f64)) -> Option<BreadboardId> {
        if !mm.0.is_finite() || !mm.1.is_finite() {
            return None;
        }
        self.breadboards
            .iter()
            .rev()
            .find(|b| crate::view::bb_body_contains(b, mm))
            .map(|b| b.id)
    }

    /// Hole nearest to `mm` within `radius_mm`, over all breadboards. Breadboards whose
    /// (rotated) bounding box, grown by the radius, misses the point are skipped.
    pub fn nearest_hole_mm(&self, mm: (f64, f64), radius_mm: f64) -> Option<(usize, Hole)> {
        if !mm.0.is_finite() || !mm.1.is_finite() || !radius_mm.is_finite() {
            return None;
        }
        let mut best: Option<(f64, usize, Hole)> = None;
        for spec in &self.breadboards {
            let (w, h) = spec.size_cells();
            let (ox, oy) = spec.origin_cell.to_mm();
            let r = radius_mm + PITCH_MM;
            if mm.0 < ox - r
                || mm.1 < oy - r
                || mm.0 > ox + w as f64 * PITCH_MM + r
                || mm.1 > oy + h as f64 * PITCH_MM + r
            {
                continue;
            }
            let bb = spec.build();
            let (bw, bh) = bb.size_cells();
            let rot = spec.rotation % 4;
            let cx = ((mm.0 - ox) / PITCH_MM).round() as i64;
            let cy = ((mm.1 - oy) / PITCH_MM).round() as i64;
            for dy in -1..=1_i64 {
                for dx in -1..=1_i64 {
                    let (gx, gy) = (cx + dx, cy + dy);
                    // Inverse of `Breadboard::hole_cell_rot`.
                    let (lx, ly) = match rot {
                        0 => (gx, gy),
                        1 => (gy, bh as i64 - 1 - gx),
                        2 => (bw as i64 - 1 - gx, bh as i64 - 1 - gy),
                        _ => (bw as i64 - 1 - gy, gx),
                    };
                    let Some(hole) = crate::view::hole_at_cell(&bb, lx, ly) else {
                        continue;
                    };
                    let Some(p) = spec.hole_mm(hole) else {
                        continue;
                    };
                    let d = ((p.0 - mm.0).powi(2) + (p.1 - mm.1).powi(2)).sqrt();
                    if d <= radius_mm && best.is_none_or(|b| d < b.0) {
                        best = Some((d, spec.id.index(), hole));
                    }
                }
            }
        }
        best.map(|(_, id, hole)| (id, hole))
    }

    /// Bounding box of board and breadboards in mm: `(min_x, min_y, max_x, max_y)`.
    pub fn bounds_mm(&self, board: Option<&Board>) -> (f64, f64, f64, f64) {
        let (ox, oy) = self.board_origin_mm();
        let mut b = (ox, oy, ox, oy);
        if let Some(l) = board.and_then(|b| b.layout.as_ref()) {
            b.2 = ox + l.width_mm;
            b.3 = oy + l.height_mm;
        }
        for spec in &self.breadboards {
            let (cw, ch) = spec.size_cells();
            let (x, y) = spec.origin_cell.to_mm();
            let (x1, y1) = (x + cw as f64 * PITCH_MM, y + ch as f64 * PITCH_MM);
            b = (b.0.min(x), b.1.min(y), b.2.max(x1), b.3.max(y1));
        }
        b
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pinboard_core::circuit::netlist::Node;

    #[test]
    fn ui_extras_roundtrip_and_old_files_load() {
        let p = Project {
            ui: serde_json::json!({"wires":[{"id":"w7","via":[[1.5,2.0]]}]}),
            ..Project::default()
        };
        let back: Project = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
        assert_eq!(back.ui, p.ui);
        let old: Project = serde_json::from_str(r#"{"board":"uno"}"#).unwrap();
        assert!(old.ui.is_null());
        assert!(!serde_json::to_string(&old).unwrap().contains("\"ui\""));
    }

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
                p.breadboards[0].preset = kind;
                p.workspace(&b).unwrap();
            }
        }
    }

    #[test]
    fn overlap_is_detected() {
        let b = load("uno");
        let mut p = Project::default_for("uno", &b);
        p.breadboards[0].origin_cell = GridPos::new(1, 1);
        assert!(p.workspace(&b).is_err());
    }

    #[test]
    fn serde_round_trip() {
        let b = load("uno");
        let mut p = Project::default_for("uno", &b);
        p.breadboards[0].preset = BreadboardKind::Half;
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
            ground: None,
        });
        let s = serde_json::to_string(&p).unwrap();
        assert_eq!(serde_json::from_str::<Project>(&s).unwrap(), p);
        assert_eq!(serde_json::from_str::<Project>("{}").unwrap().board, "uno");
    }

    // ---- free-standing (ground) parts ----

    /// A saved project without ground parts: bytes identical after load + save (no `ground` key,
    /// `origin` still written).
    #[test]
    fn old_project_round_trips_byte_identical() {
        let mut p = Project::default();
        p.components.push(PlacedPart::new(
            "led1",
            "led",
            Hole::strip('b', 3),
            Rotation::R90,
        ));
        let saved = serde_json::to_string_pretty(&p).unwrap();
        assert!(!saved.contains("ground"));
        let back: Project = serde_json::from_str(&saved).unwrap();
        assert_eq!(serde_json::to_string_pretty(&back).unwrap(), saved);
    }

    #[test]
    fn ground_part_round_trips_and_has_no_origin() {
        let mut p = Project::default();
        p.components.push(PlacedPart::on_ground(
            "battery-9v1",
            "battery-9v",
            -25.4,
            50.8,
            Rotation::R270,
        ));
        p.components.push(PlacedPart::new(
            "led1",
            "led",
            Hole::strip('b', 3),
            Rotation::R0,
        ));
        let s = serde_json::to_string_pretty(&p).unwrap();
        let v: serde_json::Value = serde_json::from_str(&s).unwrap();
        let g = &v["components"][0];
        assert!(g.get("origin").is_none(), "{g}");
        assert_eq!(g["ground"]["x_mm"], -25.4);
        assert_eq!(g["rotation"], "R270");
        assert!(v["components"][1].get("ground").is_none());
        let back: Project = serde_json::from_str(&s).unwrap();
        assert_eq!(back, p);
        assert!(back.components[0].is_ground() && !back.components[1].is_ground());
        assert_eq!(serde_json::to_string_pretty(&back).unwrap(), s);
    }

    #[test]
    fn malformed_ground_placement_is_rejected_with_a_clear_error() {
        let part = |body: &str| {
            let j = format!(r#"{{"components":[{{"id":"b1","component":"battery-9v"{body}}}]}}"#);
            serde_json::from_str::<Project>(&j)
                .map(|_| ())
                .unwrap_err()
                .to_string()
        };
        assert!(part("").contains("needs an `origin`"), "{}", part(""));
        let both =
            part(r#","origin":[0,{"Strip":{"col":"a","row":1}}],"ground":{"x_mm":0,"y_mm":0}"#);
        assert!(both.contains("both"), "{both}");
        let missing = part(r#","ground":{"x_mm":1}"#);
        assert!(missing.contains("y_mm"), "{missing}");
        let text = part(r#","ground":{"x_mm":"a","y_mm":0}"#);
        assert!(text.contains("invalid type"), "{text}");
        let extra = part(r#","ground":{"x_mm":0,"y_mm":0,"z":1}"#);
        assert!(extra.contains("unknown field"), "{extra}");
        let far = part(r#","ground":{"x_mm":1e9,"y_mm":0}"#);
        assert!(far.contains("x_mm must be a finite number"), "{far}");
        let rot = part(r#","ground":{"x_mm":0,"y_mm":0},"rotation":"R45""#);
        assert!(rot.contains("R45") || rot.contains("variant"), "{rot}");
    }

    #[test]
    fn ground_part_builds_a_circuit_spec_without_holes_and_survives_breadboard_removal() {
        let l = lib();
        let mut p = Project::default();
        p.components.push(PlacedPart::on_ground(
            "battery-9v1",
            "battery-9v",
            0.0,
            100.0,
            Rotation::R0,
        ));
        let spec = p.to_circuit_spec(&l).unwrap();
        assert!(spec.components[0].holes.is_empty());
        let id = p.breadboards[0].id;
        assert!(p.remove_breadboard(id));
        assert_eq!(p.components.len(), 1, "a ground part has no breadboard");
        let uno =
            pinboard_core::board::Board::from_toml_str(include_str!("../../boards/uno/board.toml"))
                .unwrap();
        // Unwired pins are warned about; the ground part is never reported as misplaced.
        let w = p.validate(&l, &uno);
        assert!(
            w.iter()
                .all(|m| !m.contains("breadboard") && !m.contains("hole")),
            "{w:?}"
        );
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
    fn saved_sample_with_overrides_still_loads() {
        // A project file as saved before the part registry: instance overrides by field name.
        let saved = r#"{"board":"uno","components":[
            {"id":"led1","component":"led","origin":[0,{"Strip":{"col":"b","row":10}}],"color":"blue"},
            {"id":"r1","component":"resistor","origin":[0,{"Strip":{"col":"c","row":11}}],"resistance_ohm":330.0}]}"#;
        let p: Project = serde_json::from_str(saved).unwrap();
        let l = lib();
        let spec = p.to_circuit_spec(&l).unwrap();
        assert_eq!(spec.components[0].component, "led@blue");
        assert_eq!(spec.components[1].component, "resistor@330ohm");
        let inst = p.instance_library(&l);
        let led = inst.get("led@blue").unwrap();
        assert_eq!(led.behavior.params["color"].as_str(), Some("blue"));
        assert_eq!(led.led_forward_voltage_v(), Some(3.0));
        let r = inst.get("resistor@330ohm").unwrap();
        assert_eq!(r.behavior.params["resistance_ohm"].as_float(), Some(330.0));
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
        assert_eq!(p.breadboards.len(), 1);
        assert_eq!(p.breadboards[0].preset, BreadboardKind::Full);
        assert_eq!(p.breadboards[0].origin_cell, GridPos::new(30, 0));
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

    #[test]
    fn old_single_breadboard_json_migrates() {
        let old = r#"{"board":"uno","breadboard":"Half","board_origin":{"x":0,"y":0},"breadboard_origin":{"x":12,"y":3},"components":[{"id":"r1","component":"resistor","origin":[0,{"Strip":{"col":"b","row":3}}]}],"wires":[{"a":{"BoardPin":"D13"},"b":{"Hole":{"breadboard":0,"hole":{"Strip":{"col":"a","row":5}}}}}],"hex_path":"x.hex"}"#;
        let p: Project = serde_json::from_str(old).unwrap();
        assert_eq!(p.breadboards.len(), 1);
        assert_eq!(p.breadboards[0].id, BreadboardId(0));
        assert_eq!(p.breadboards[0].preset, BreadboardKind::Half);
        assert_eq!(p.breadboards[0].origin_cell, GridPos::new(12, 3));
        assert_eq!(p.hex_path, "x.hex");
        assert!(p
            .check_wire(&p.wires[0].a, &Node::BoardPin("D12".into()))
            .is_ok());
        let back: Project = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
        assert_eq!(back, p);
    }

    #[test]
    fn two_breadboards_spec_hit_test_and_history() {
        let b = load("uno");
        let mut p = Project::default_for("uno", &b);
        let id = p
            .add_breadboard(&b, BreadboardPreset::Mini, GridPos::new(30, 30), 1)
            .unwrap();
        assert_eq!(id, BreadboardId(1));
        assert!(p
            .add_breadboard(&b, BreadboardPreset::Mini, GridPos::new(30, 30), 0)
            .is_err());
        let lib = ComponentLibrary::scan(format!("{}/../components", env!("CARGO_MANIFEST_DIR")))
            .unwrap();
        let mut part = PlacedPart::new("r1", "resistor", Hole::strip('b', 3), Rotation::R0);
        part.origin.0 = 1;
        p.add_part(part);
        let spec = p.to_circuit_spec(&lib).unwrap();
        assert_eq!(spec.breadboards.len(), 2);
        assert!(spec.components[0].holes.iter().all(|h| h.0 == 1));
        // Hit test finds holes on the rotated second breadboard and not on empty canvas.
        let target = p.breadboards[1].hole_mm(Hole::strip('c', 4)).unwrap();
        assert_eq!(
            p.nearest_hole_mm(target, 1.0),
            Some((1, Hole::strip('c', 4)))
        );
        assert_eq!(p.nearest_hole_mm((-500.0, -500.0), 1.0), None);
        let first = p.breadboards[0].hole_mm(Hole::strip('a', 1)).unwrap();
        assert_eq!(
            p.nearest_hole_mm(first, 1.0),
            Some((0, Hole::strip('a', 1)))
        );
        // Wires may use either breadboard; unknown ids are rejected.
        let n = |bb, r| Node::Hole {
            breadboard: bb,
            hole: Hole::strip('a', r),
        };
        assert!(p.add_wire(n(0, 1), n(1, 1)).is_ok());
        assert_eq!(
            p.add_wire(n(0, 1), n(5, 1)),
            Err(WireError::UnknownBreadboard)
        );
        // Revision and undo cover breadboards.
        let rev = p.revision();
        let mut h = History::default();
        h.record(&p);
        assert!(p.remove_breadboard(BreadboardId(1)));
        assert_ne!(p.revision(), rev);
        assert_eq!(p.breadboards.len(), 1);
        assert!(p.components.is_empty() && p.wires.is_empty());
        assert!(h.undo(&mut p));
        assert_eq!(p.breadboards.len(), 2);
        assert_eq!(p.components.len(), 1);
    }
}
