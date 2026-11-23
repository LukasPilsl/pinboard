//! Board art: a vector picture of a real board (outline, silkscreen, component bodies, labels).
//!
//! Coordinates are millimetres in BOARD coordinates with the origin at the top-left corner and Y
//! pointing DOWN (screen convention). The generator (`tools/board-art`) has already applied
//! `y_screen = height_mm - y_eagle`, so a consumer only adds the board origin and scales.
//! Colors are semantic roles, never RGB, so a theme maps them.
//!
//! Draw order: layers that are not `Copper` in file order, then `components` in order, then `Copper`
//! layers (through-hole pads), then `labels`. `ColorRole::Hole` means "the canvas background".
//!
//! The generated files under `boards/*/art.json` derive from the Arduino Eagle designs, licensed
//! CC BY-SA 4.0 (see `NOTICE-art.md`). This module's code is MIT OR Apache-2.0.
use serde::{Deserialize, Serialize};
use std::path::Path;

/// Semantic color role.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ColorRole {
    PcbTeal,
    Copper,
    SilkWhite,
    PadGold,
    ChipBlack,
    Metal,
    ConnectorBlack,
    LedRed,
    LedYellow,
    LedGreen,
    CapacitorTan,
    ResistorBody,
    /// Cut-out: drawn in the canvas background color.
    Hole,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LayerKind {
    BoardFill,
    Copper,
    SolderMask,
    Silkscreen,
    Docu,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PartKind {
    Mcu,
    UsbConnector,
    DcJack,
    ResetButton,
    Crystal,
    Led,
    Capacitor,
    Resistor,
    Header,
    Regulator,
    Other,
}

/// Filled shapes: `Rect`, `RoundedRect`, `Circle`, `Polygon` (simple, any winding, may be concave).
/// Stroked shapes: `Line`, `Arc`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "snake_case")]
pub enum Shape {
    Rect {
        x0: f64,
        y0: f64,
        x1: f64,
        y1: f64,
        color: ColorRole,
    },
    RoundedRect {
        x0: f64,
        y0: f64,
        x1: f64,
        y1: f64,
        radius: f64,
        color: ColorRole,
    },
    Circle {
        x: f64,
        y: f64,
        r: f64,
        color: ColorRole,
    },
    Line {
        x0: f64,
        y0: f64,
        x1: f64,
        y1: f64,
        width: f64,
        color: ColorRole,
    },
    Polygon {
        points: Vec<[f64; 2]>,
        color: ColorRole,
    },
    /// Stroked arc around (x, y). Angles in degrees in the Y-down plane: 0 = +x, increasing toward
    /// +y (clockwise on screen). A sweep of 360 is a ring.
    Arc {
        x: f64,
        y: f64,
        r: f64,
        start_deg: f64,
        sweep_deg: f64,
        width: f64,
        color: ColorRole,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ArtLayer {
    pub kind: LayerKind,
    pub shapes: Vec<Shape>,
}

/// Printed text. Anchor = baseline-left corner of the text; `rotation_deg` is counter-clockwise as
/// seen on screen.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ArtLabel {
    pub text: String,
    pub x_mm: f64,
    pub y_mm: f64,
    pub size_mm: f64,
    pub rotation_deg: f64,
    pub color_role: ColorRole,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ArtPart {
    pub name: String,
    pub kind: PartKind,
    /// `[x0, y0, x1, y1]` of the body (x0 <= x1, y0 <= y1).
    pub bbox: [f64; 4],
    pub shapes: Vec<Shape>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BoardArt {
    pub name: String,
    /// Source design and license, e.g. "Arduino UNO-TH_Rev3e.brd, CC BY-SA 4.0".
    pub source: String,
    pub width_mm: f64,
    pub height_mm: f64,
    pub layers: Vec<ArtLayer>,
    pub labels: Vec<ArtLabel>,
    pub components: Vec<ArtPart>,
}

#[derive(Debug)]
pub enum ArtError {
    Io(std::io::Error),
    Json(serde_json::Error),
    Invalid(String),
}

impl std::fmt::Display for ArtError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ArtError::Io(e) => write!(f, "art io error: {e}"),
            ArtError::Json(e) => write!(f, "art json error: {e}"),
            ArtError::Invalid(s) => write!(f, "invalid art: {s}"),
        }
    }
}

impl std::error::Error for ArtError {}

/// Points along an arc (Y-down plane, see `Shape::Arc`), one every 10 degrees at most. A sweep
/// of 360 returns a closed ring (first point repeated at the end).
pub fn arc_points(x: f64, y: f64, r: f64, start_deg: f64, sweep_deg: f64) -> Vec<[f64; 2]> {
    let n = ((sweep_deg.abs() / 10.0).ceil() as usize).clamp(2, 72);
    (0..=n)
        .map(|i| {
            let a = (start_deg + sweep_deg * i as f64 / n as f64).to_radians();
            [x + r * a.cos(), y + r * a.sin()]
        })
        .collect()
}

impl Shape {
    /// Axis-aligned bounds `[x0, y0, x1, y1]` (stroke width ignored).
    pub fn bounds(&self) -> [f64; 4] {
        match self {
            Shape::Rect { x0, y0, x1, y1, .. } | Shape::RoundedRect { x0, y0, x1, y1, .. } => {
                [x0.min(*x1), y0.min(*y1), x0.max(*x1), y0.max(*y1)]
            }
            Shape::Circle { x, y, r, .. } | Shape::Arc { x, y, r, .. } => {
                [x - r, y - r, x + r, y + r]
            }
            Shape::Line { x0, y0, x1, y1, .. } => {
                [x0.min(*x1), y0.min(*y1), x0.max(*x1), y0.max(*y1)]
            }
            Shape::Polygon { points, .. } => {
                let mut b = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
                for p in points {
                    b = [
                        b[0].min(p[0]),
                        b[1].min(p[1]),
                        b[2].max(p[0]),
                        b[3].max(p[1]),
                    ];
                }
                b
            }
        }
    }

    fn finite(&self) -> bool {
        self.bounds().iter().all(|v| v.is_finite())
    }
}

impl BoardArt {
    pub fn from_json_str(s: &str) -> Result<BoardArt, ArtError> {
        let a: BoardArt = serde_json::from_str(s).map_err(ArtError::Json)?;
        a.validate()?;
        Ok(a)
    }

    pub fn load(path: impl AsRef<Path>) -> Result<BoardArt, ArtError> {
        let s = std::fs::read_to_string(path).map_err(ArtError::Io)?;
        Self::from_json_str(&s)
    }

    /// Canonical serialization (compact JSON plus a trailing newline).
    pub fn to_json_string(&self) -> String {
        let mut s = serde_json::to_string(self).expect("BoardArt serializes");
        s.push('\n');
        s
    }

    /// Every shape of every layer and component.
    pub fn all_shapes(&self) -> impl Iterator<Item = &Shape> {
        self.layers
            .iter()
            .flat_map(|l| l.shapes.iter())
            .chain(self.components.iter().flat_map(|c| c.shapes.iter()))
    }

    pub fn validate(&self) -> Result<(), ArtError> {
        let bad = |m: String| Err(ArtError::Invalid(m));
        let pos = |v: f64| v.is_finite() && v > 0.0;
        if !pos(self.width_mm) || !pos(self.height_mm) {
            return bad("width/height must be positive".into());
        }
        if self.all_shapes().any(|s| !s.finite()) {
            return bad("non-finite shape coordinate".into());
        }
        for s in self.all_shapes() {
            if let Shape::Polygon { points, .. } = s {
                if points.len() < 3 {
                    return bad("polygon with fewer than 3 points".into());
                }
            }
        }
        for l in &self.labels {
            if !(l.x_mm.is_finite() && l.y_mm.is_finite() && l.size_mm.is_finite()) {
                return bad(format!("non-finite label {}", l.text));
            }
        }
        for c in &self.components {
            if c.bbox[0] > c.bbox[2]
                || c.bbox[1] > c.bbox[3]
                || c.bbox.iter().any(|v| !v.is_finite())
            {
                return bad(format!("bad bbox of {}", c.name));
            }
        }
        Ok(())
    }
}
