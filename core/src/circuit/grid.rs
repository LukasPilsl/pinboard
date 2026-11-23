//! 2.54 mm grid snapping and placement of the board and breadboards.
use super::breadboard::{Breadboard, BreadboardSpec};
use crate::board::Board;
use serde::{Deserialize, Serialize};

/// 0.1 inch pitch in millimetres.
pub const PITCH_MM: f64 = 2.54;
/// Largest allowed absolute cell coordinate.
pub const MAX_CELL: i32 = 1_000_000;

/// A cell on the 2.54 mm grid. `x` grows right, `y` grows down.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default, Serialize, Deserialize,
)]
pub struct GridPos {
    pub x: i32,
    pub y: i32,
}

impl GridPos {
    pub fn new(x: i32, y: i32) -> Self {
        GridPos { x, y }
    }
    /// Position of this cell in millimetres.
    pub fn to_mm(self) -> (f64, f64) {
        (self.x as f64 * PITCH_MM, self.y as f64 * PITCH_MM)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GridError {
    NonFinite,
    OutOfRange,
    BoardHasNoLayout,
    BoardAlreadyPlaced,
    EmptySize,
    /// Overlap between the new item and an already placed one.
    Overlap {
        new: String,
        existing: String,
    },
}

impl std::fmt::Display for GridError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            GridError::NonFinite => write!(f, "coordinate is NaN or infinite"),
            GridError::OutOfRange => write!(f, "coordinate outside the supported range"),
            GridError::BoardHasNoLayout => write!(f, "board has no [layout] section"),
            GridError::BoardAlreadyPlaced => write!(f, "a board is already placed"),
            GridError::EmptySize => write!(f, "item has zero size"),
            GridError::Overlap { new, existing } => write!(f, "{new} overlaps {existing}"),
        }
    }
}
impl std::error::Error for GridError {}

/// Snap millimetres to the nearest grid cell. Exact half-pitch values round
/// away from zero (1.27 mm -> cell 1, -1.27 mm -> cell -1).
pub fn snap(x_mm: f64, y_mm: f64) -> Result<GridPos, GridError> {
    Ok(GridPos {
        x: snap_axis(x_mm)?,
        y: snap_axis(y_mm)?,
    })
}

fn snap_axis(v: f64) -> Result<i32, GridError> {
    if !v.is_finite() {
        return Err(GridError::NonFinite);
    }
    let c = (v / PITCH_MM).round();
    if c.abs() > MAX_CELL as f64 {
        return Err(GridError::OutOfRange);
    }
    Ok(c as i32)
}

/// Rectangle in cells: `origin` plus `w` x `h` cells (half-open).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rect {
    pub origin: GridPos,
    pub w: u32,
    pub h: u32,
}

impl Rect {
    /// True when the interiors intersect (touching edges do not overlap).
    pub fn overlaps(&self, o: &Rect) -> bool {
        let (ax0, ay0) = (self.origin.x as i64, self.origin.y as i64);
        let (bx0, by0) = (o.origin.x as i64, o.origin.y as i64);
        ax0 < bx0 + o.w as i64
            && bx0 < ax0 + self.w as i64
            && ay0 < by0 + o.h as i64
            && by0 < ay0 + self.h as i64
    }
}

fn check_origin(o: GridPos) -> Result<(), GridError> {
    if !(-MAX_CELL..=MAX_CELL).contains(&o.x) || !(-MAX_CELL..=MAX_CELL).contains(&o.y) {
        Err(GridError::OutOfRange)
    } else {
        Ok(())
    }
}

/// Positions of the board and breadboards on the grid.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Workspace {
    pub board: Option<Rect>,
    pub breadboards: Vec<BreadboardSpec>,
}

impl Workspace {
    pub fn new() -> Self {
        Self::default()
    }

    /// Place the board using its `[layout]` size.
    pub fn place_board(&mut self, origin: GridPos, board: &Board) -> Result<(), GridError> {
        let l = board.layout.as_ref().ok_or(GridError::BoardHasNoLayout)?;
        self.place_board_size(origin, l.width_mm, l.height_mm)
    }

    /// Place a board of the given size in mm.
    pub fn place_board_size(
        &mut self,
        origin: GridPos,
        width_mm: f64,
        height_mm: f64,
    ) -> Result<(), GridError> {
        check_origin(origin)?;
        if !width_mm.is_finite() || !height_mm.is_finite() {
            return Err(GridError::NonFinite);
        }
        if width_mm <= 0.0 || height_mm <= 0.0 {
            return Err(GridError::EmptySize);
        }
        if self.board.is_some() {
            return Err(GridError::BoardAlreadyPlaced);
        }
        let r = Rect {
            origin,
            w: cells(width_mm)?,
            h: cells(height_mm)?,
        };
        for (i, bb) in self.breadboards.iter().enumerate() {
            if r.overlaps(&spec_rect(bb)) {
                return Err(GridError::Overlap {
                    new: "board".into(),
                    existing: format!("breadboard {i}"),
                });
            }
        }
        self.board = Some(r);
        Ok(())
    }

    /// Place an unrotated breadboard under the next free id; returns its index.
    pub fn place_breadboard(
        &mut self,
        origin: GridPos,
        bb: &Breadboard,
    ) -> Result<usize, GridError> {
        let id = self
            .breadboards
            .iter()
            .map(|b| b.id.0 + 1)
            .max()
            .unwrap_or(0);
        self.place_spec(BreadboardSpec::from_breadboard(id, bb).at(origin, 0))
    }

    /// Place a breadboard (origin and rotation from the spec); returns its index.
    /// Touching edges are allowed, interiors may not overlap the board or another breadboard.
    pub fn place_spec(&mut self, spec: BreadboardSpec) -> Result<usize, GridError> {
        self.check_spec(&spec, None)?;
        self.breadboards.push(spec);
        Ok(self.breadboards.len() - 1)
    }

    /// Whether `spec` could be placed (e.g. while dragging). `ignore` is the id of a
    /// breadboard being moved, which does not count as an obstacle.
    pub fn check_spec(
        &self,
        spec: &BreadboardSpec,
        ignore: Option<super::breadboard::BreadboardId>,
    ) -> Result<(), GridError> {
        check_origin(spec.origin_cell)?;
        let r = spec_rect(spec);
        if let Some(b) = &self.board {
            if r.overlaps(b) {
                return Err(GridError::Overlap {
                    new: "breadboard".into(),
                    existing: "board".into(),
                });
            }
        }
        for (i, o) in self.breadboards.iter().enumerate() {
            if Some(o.id) != ignore && r.overlaps(&spec_rect(o)) {
                return Err(GridError::Overlap {
                    new: "breadboard".into(),
                    existing: format!("breadboard {i}"),
                });
            }
        }
        Ok(())
    }

    /// Index of the breadboard with this id.
    pub fn index_of(&self, id: super::breadboard::BreadboardId) -> Option<usize> {
        self.breadboards.iter().position(|b| b.id == id)
    }
}

fn cells(mm: f64) -> Result<u32, GridError> {
    let c = (mm / PITCH_MM - 1e-9).ceil();
    if c > (2 * MAX_CELL) as f64 {
        return Err(GridError::OutOfRange);
    }
    Ok((c as u32).max(1))
}

fn spec_rect(spec: &BreadboardSpec) -> Rect {
    let (w, h) = spec.size_cells();
    Rect {
        origin: spec.origin_cell,
        w,
        h,
    }
}
