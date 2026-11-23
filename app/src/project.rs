//! App-side project model: what is on the canvas. Serializable; egui-independent.
//! Placement (components, wires) is added by pushing to `components` / `wires`; the canvas
//! and the core spec conversion already read them.
use pinboard_core::board::Board;
use pinboard_core::circuit::breadboard::{Breadboard, Hole};
use pinboard_core::circuit::circuit::CircuitSpec;
use pinboard_core::circuit::grid::{GridError, GridPos, Workspace, PITCH_MM};
use pinboard_core::circuit::netlist::Wire;
use serde::{Deserialize, Serialize};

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

/// A component placed on the breadboard (not drawn or solved yet).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlacedPart {
    /// Unique instance id.
    pub id: String,
    /// Component name in the component library.
    pub component: String,
    /// Breadboard index and hole of the component's pin 0.
    pub origin: (usize, Hole),
    pub rotation: Rotation,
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

    /// Core circuit description. Components are not converted yet (their pin-to-hole
    /// mapping needs the component library): only breadboard and wires.
    pub fn to_circuit_spec(&self) -> CircuitSpec {
        CircuitSpec {
            breadboards: vec![self.breadboard.build()],
            wires: self.wires.clone(),
            components: Vec::new(),
        }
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
        });
        let s = serde_json::to_string(&p).unwrap();
        assert_eq!(serde_json::from_str::<Project>(&s).unwrap(), p);
        assert_eq!(serde_json::from_str::<Project>("{}").unwrap().board, "uno");
        assert_eq!(p.to_circuit_spec().wires.len(), 1);
    }

    #[test]
    fn bounds_cover_both() {
        let b = load("uno");
        let p = Project::default_for("uno", &b);
        let (x0, y0, x1, y1) = p.bounds_mm(Some(&b));
        assert!(x0 <= 0.0 && y0 <= 0.0 && x1 > 68.58 && y1 >= 53.34);
    }
}
