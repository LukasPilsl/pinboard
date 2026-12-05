//! Pure placement logic (no UI types): where a component's legs land on the breadboard, whether the
//! placement is valid, and hit-test helpers. Pin offsets come from the component footprint (mm,
//! relative to pin 0) and are snapped to the 2.54 mm grid.
use crate::project::{PlacedPart, Rotation};
use crate::view::hole_at_cell;
use pinboard_core::circuit::breadboard::{Breadboard, BreadboardSpec, Hole};
use pinboard_core::circuit::component::Component;
use pinboard_core::circuit::component_loader::ComponentLibrary;
use pinboard_core::circuit::grid::PITCH_MM;
use std::collections::HashMap;

/// (breadboard id, hole) to the id of the part whose leg sits in it (one leg per hole).
pub type Occupancy = HashMap<(usize, Hole), String>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlaceError {
    /// The component has no pins or the anchor is not a hole.
    NoAnchor,
    /// Leg `pin` (index into the component's pins) is not on a hole of the breadboard.
    OutOfBounds { pin: usize },
    /// Leg `pin` lands on a hole used by part `by` (or by another leg of the same part).
    Occupied { pin: usize, by: String },
}

impl std::fmt::Display for PlaceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PlaceError::NoAnchor => write!(f, "no hole under the cursor"),
            PlaceError::OutOfBounds { pin } => write!(f, "pin {} is off the breadboard", pin + 1),
            PlaceError::Occupied { pin, by } => {
                write!(f, "pin {} hits a hole used by {by}", pin + 1)
            }
        }
    }
}

/// Rotate a point by quarter turns clockwise on screen (y down).
pub fn rotate(x: f64, y: f64, rot: Rotation) -> (f64, f64) {
    match rot {
        Rotation::R0 => (x, y),
        Rotation::R90 => (-y, x),
        Rotation::R180 => (-x, -y),
        Rotation::R270 => (y, -x),
    }
}

/// Pin positions in mm relative to pin 0, rotated.
pub fn pin_offsets_mm(def: &Component, rot: Rotation) -> Vec<(f64, f64)> {
    let Some(p0) = def.pins.first() else {
        return Vec::new();
    };
    def.pins
        .iter()
        .map(|p| rotate(p.x_mm - p0.x_mm, p.y_mm - p0.y_mm, rot))
        .collect()
}

/// Pin offsets in grid cells relative to pin 0.
pub fn pin_offsets_cells(def: &Component, rot: Rotation) -> Vec<(i64, i64)> {
    pin_offsets_mm(def, rot)
        .into_iter()
        .map(|(x, y)| ((x / PITCH_MM).round() as i64, (y / PITCH_MM).round() as i64))
        .collect()
}

/// Body outline of a component in mm relative to pin 0.
#[derive(Debug, Clone, PartialEq)]
pub struct Geom {
    pub pins: Vec<(f64, f64)>,
    pub center: (f64, f64),
    pub half: (f64, f64),
}

impl Geom {
    pub fn of(def: &Component, rot: Rotation) -> Geom {
        let pins = pin_offsets_mm(def, rot);
        let (mut x0, mut y0, mut x1, mut y1) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
        for &(x, y) in &pins {
            x0 = x0.min(x);
            y0 = y0.min(y);
            x1 = x1.max(x);
            y1 = y1.max(y);
        }
        let (w, h) = match rot {
            Rotation::R0 | Rotation::R180 => (def.footprint.width_mm, def.footprint.height_mm),
            _ => (def.footprint.height_mm, def.footprint.width_mm),
        };
        let min = PITCH_MM * 0.6;
        Geom {
            pins,
            center: ((x0 + x1) / 2.0, (y0 + y1) / 2.0),
            half: ((w / 2.0).max(min), (h / 2.0).max(min)),
        }
    }

    /// Whether `p` (mm relative to pin 0) is inside the body.
    pub fn contains(&self, p: (f64, f64)) -> bool {
        (p.0 - self.center.0).abs() <= self.half.0 && (p.1 - self.center.1).abs() <= self.half.1
    }
}

/// Hole of each leg when pin 0 sits on `anchor`. Errors only for off-board legs.
pub fn leg_holes(
    bb: &Breadboard,
    def: &Component,
    anchor: Hole,
    rot: Rotation,
) -> Result<Vec<Hole>, PlaceError> {
    let (ax, ay) = bb.hole_cell(anchor).ok_or(PlaceError::NoAnchor)?;
    if def.pins.is_empty() {
        return Err(PlaceError::NoAnchor);
    }
    pin_offsets_cells(def, rot)
        .iter()
        .enumerate()
        .map(|(pin, &(dx, dy))| {
            hole_at_cell(bb, ax as i64 + dx, ay as i64 + dy).ok_or(PlaceError::OutOfBounds { pin })
        })
        .collect()
}

/// Result of validating one placement.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Check {
    /// Leg holes, empty when a leg is off the board.
    pub holes: Vec<Hole>,
    pub error: Option<PlaceError>,
    /// Allowed but suspicious (two legs in one strip).
    pub warnings: Vec<String>,
}

impl Check {
    pub fn ok(&self) -> bool {
        self.error.is_none()
    }
}

/// Validate a placement on breadboard `bb_id` (model `bb`). `ignore` is the id of a part being
/// moved (its own holes are free). Holes of other breadboards never collide.
pub fn check(
    bb_id: usize,
    bb: &Breadboard,
    def: &Component,
    anchor: Hole,
    rot: Rotation,
    occ: &Occupancy,
    ignore: Option<&str>,
) -> Check {
    let holes = match leg_holes(bb, def, anchor, rot) {
        Ok(h) => h,
        Err(e) => {
            return Check {
                error: Some(e),
                ..Check::default()
            }
        }
    };
    let mut c = Check::default();
    for (i, h) in holes.iter().enumerate() {
        if holes[..i].contains(h) {
            c.error = Some(PlaceError::Occupied {
                pin: i,
                by: "itself".into(),
            });
            break;
        }
        if let Some(by) = occ.get(&(bb_id, *h)).filter(|b| Some(b.as_str()) != ignore) {
            c.error = Some(PlaceError::Occupied {
                pin: i,
                by: by.clone(),
            });
            break;
        }
    }
    for i in 0..holes.len() {
        for j in i + 1..holes.len() {
            if holes[i] != holes[j] && bb.group(holes[i]) == bb.group(holes[j]) {
                c.warnings
                    .push(format!("pins {} and {} share a strip", i + 1, j + 1));
            }
        }
    }
    c.holes = holes;
    c
}

/// Holes used by `parts`, per breadboard (parts that fail to resolve are skipped).
pub fn occupancy(
    boards: &[BreadboardSpec],
    parts: &[PlacedPart],
    lib: &ComponentLibrary,
) -> Occupancy {
    let mut occ = Occupancy::new();
    for p in parts.iter().filter(|p| !p.is_ground()) {
        let Some(spec) = boards.iter().find(|b| b.id.index() == p.origin.0) else {
            continue;
        };
        if let Some(def) = lib.get(&p.component) {
            if let Ok(h) = leg_holes(&spec.build(), def, p.origin.1, p.rotation) {
                for hole in h {
                    occ.insert((p.origin.0, hole), p.id.clone());
                }
            }
        }
    }
    occ
}

/// Distance from `p` to the segment `a`-`b`.
pub fn dist_to_segment(p: (f64, f64), a: (f64, f64), b: (f64, f64)) -> f64 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len2 = dx * dx + dy * dy;
    let t = if len2 > 0.0 {
        (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    ((p.0 - (a.0 + t * dx)).powi(2) + (p.1 - (a.1 + t * dy)).powi(2)).sqrt()
}

// ---------------------------------------------------------------- free-standing parts

/// Axis-aligned box in world mm: (x0, y0, x1, y1).
pub type MmRect = (f64, f64, f64, f64);

/// Snap a world coordinate to the ground grid (2.54 mm), so pin tips land on grid points.
pub fn snap_ground(v: f64) -> f64 {
    (v / PITCH_MM).round() * PITCH_MM
}

/// Box a free-standing part occupies with pin 0 at `pos`: its body plus every pin.
pub fn ground_rect(def: &Component, pos: (f64, f64), rot: Rotation) -> MmRect {
    let g = Geom::of(def, rot);
    let (mut x0, mut y0) = (g.center.0 - g.half.0, g.center.1 - g.half.1);
    let (mut x1, mut y1) = (g.center.0 + g.half.0, g.center.1 + g.half.1);
    for &(x, y) in &g.pins {
        x0 = x0.min(x);
        y0 = y0.min(y);
        x1 = x1.max(x);
        y1 = y1.max(y);
    }
    (x0 + pos.0, y0 + pos.1, x1 + pos.0, y1 + pos.1)
}

/// Whether two boxes overlap (touching is fine).
pub fn rects_overlap(a: MmRect, b: MmRect) -> bool {
    const EPS: f64 = 1e-9;
    a.0 < b.2 - EPS && b.0 < a.2 - EPS && a.1 < b.3 - EPS && b.1 < a.3 - EPS
}

/// Everything a free-standing part must not overlap: the board box (`board_mm` = width, height
/// at the world origin), every breadboard and every other free-standing part except `ignore`.
pub fn ground_blockers(
    board_mm: (f64, f64),
    boards: &[BreadboardSpec],
    parts: &[PlacedPart],
    lib: &ComponentLibrary,
    ignore: Option<&str>,
) -> Vec<MmRect> {
    let mut out = vec![(0.0, 0.0, board_mm.0, board_mm.1)];
    for b in boards {
        let (w, h) = b.size_cells();
        let (x, y) = b.origin_cell.to_mm();
        out.push((
            x,
            y,
            x + f64::from(w) * PITCH_MM,
            y + f64::from(h) * PITCH_MM,
        ));
    }
    for p in parts {
        let (Some(g), Some(def)) = (p.ground, lib.get(&p.component)) else {
            continue;
        };
        if Some(p.id.as_str()) != ignore {
            out.push(ground_rect(def, (g.x_mm, g.y_mm), p.rotation));
        }
    }
    out
}

/// Index into `blockers` of the first box a part at `pos` overlaps, or `None` when it fits.
pub fn ground_check(
    def: &Component,
    pos: (f64, f64),
    rot: Rotation,
    blockers: &[MmRect],
) -> Option<usize> {
    let r = ground_rect(def, pos, rot);
    blockers.iter().position(|b| rects_overlap(r, *b))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::Rotation::*;
    use pinboard_core::circuit::breadboard::BreadboardPreset;

    fn lib() -> ComponentLibrary {
        ComponentLibrary::scan(format!("{}/../components", env!("CARGO_MANIFEST_DIR"))).unwrap()
    }
    fn h(c: char, r: u32) -> Hole {
        Hole::strip(c, r)
    }
    fn holes(name: &str, anchor: Hole, rot: Rotation) -> Result<Vec<Hole>, PlaceError> {
        let l = lib();
        leg_holes(&Breadboard::full(), l.get(name).unwrap(), anchor, rot)
    }

    #[test]
    fn resistor_400_mil_spans_four_columns() {
        assert_eq!(
            holes("resistor", h('c', 5), R0).unwrap(),
            [h('c', 5), h('c', 9)]
        );
        // 90 degrees clockwise: legs go down one column, a to e.
        assert_eq!(
            holes("resistor", h('a', 5), R90).unwrap(),
            [h('a', 5), h('e', 5)]
        );
    }

    #[test]
    fn resistor_vertical_crossing_gap_is_off_board() {
        // a..e is only 5 rows: 4 steps from b lands on the gap.
        assert_eq!(
            holes("resistor", h('b', 5), R90).unwrap_err(),
            PlaceError::OutOfBounds { pin: 1 }
        );
    }

    #[test]
    fn led_and_rotations() {
        assert_eq!(holes("led", h('b', 3), R0).unwrap(), [h('b', 3), h('b', 4)]);
        assert_eq!(
            holes("led", h('b', 3), R90).unwrap(),
            [h('b', 3), h('c', 3)]
        );
        assert_eq!(
            holes("led", h('b', 3), R180).unwrap(),
            [h('b', 3), h('b', 2)]
        );
        assert_eq!(
            holes("led", h('b', 3), R270).unwrap(),
            [h('b', 3), h('a', 3)]
        );
    }

    #[test]
    fn button_straddles_center_gap() {
        let got = holes("pushbutton", h('e', 10), R0).unwrap();
        assert_eq!(got, [h('e', 10), h('f', 10), h('e', 12), h('f', 12)]);
        let bb = Breadboard::full();
        assert_ne!(bb.group(got[0]), bb.group(got[1]));
        // Anchored on d it cannot reach the other half.
        assert!(holes("pushbutton", h('d', 10), R0).is_err());
    }

    #[test]
    fn out_of_bounds_edges() {
        assert!(holes("led", h('a', 1), R180).is_err());
        assert!(holes("led", h('a', 1), R270).is_err());
        assert!(holes("led", h('j', 63), R0).is_err());
        assert!(holes("resistor", h('c', 62), R0).is_err());
        assert!(holes("led", h('a', 1), R0).is_ok());
        let rail = Hole::rail(
            pinboard_core::circuit::RailSide::Top,
            pinboard_core::circuit::Polarity::Plus,
            0,
        );
        assert!(holes("led", rail, R0).is_ok());
    }

    #[test]
    fn every_component_checks_at_many_anchors_without_panic() {
        let l = lib();
        let bb = Breadboard::half();
        for name in ["led", "resistor", "pushbutton", "jumper"] {
            let def = l.get(name).unwrap();
            for anchor in bb.holes() {
                for rot in [R0, R90, R180, R270] {
                    let c = check(0, &bb, def, anchor, rot, &Occupancy::new(), None);
                    assert_eq!(c.ok(), !c.holes.is_empty());
                }
            }
        }
    }

    #[test]
    fn occupied_and_ignore() {
        let l = lib();
        let bb = Breadboard::full();
        let led = l.get("led").unwrap();
        let part = PlacedPart::new("led1", "led", h('b', 3), R0);
        let occ = occupancy(
            &[BreadboardSpec::new(0, BreadboardPreset::Full)],
            &[part],
            &l,
        );
        assert_eq!(occ.len(), 2);
        let c = check(0, &bb, led, h('b', 4), R0, &occ, None);
        assert_eq!(
            c.error,
            Some(PlaceError::Occupied {
                pin: 0,
                by: "led1".into()
            })
        );
        assert!(check(0, &bb, led, h('b', 4), R0, &occ, Some("led1")).ok());
        assert!(check(0, &bb, led, h('b', 5), R0, &occ, None).ok());
    }

    #[test]
    fn occupancy_is_keyed_per_breadboard() {
        let l = lib();
        let led = l.get("led").unwrap();
        let boards = [
            BreadboardSpec::new(0, BreadboardPreset::Full),
            BreadboardSpec::new(1, BreadboardPreset::Half),
        ];
        let on0 = PlacedPart::new("a", "led", h('b', 3), R0);
        let mut on1 = PlacedPart::new("b", "led", h('b', 3), R0);
        on1.origin.0 = 1;
        let occ = occupancy(&boards, &[on0, on1.clone()], &l);
        assert_eq!(occ.len(), 4, "same hole names on two boards do not collide");
        assert_eq!(occ.get(&(0, h('b', 3))).map(String::as_str), Some("a"));
        assert_eq!(occ.get(&(1, h('b', 3))).map(String::as_str), Some("b"));
        let bb0 = Breadboard::full();
        assert!(!check(0, &bb0, led, h('b', 3), R0, &occ, None).ok());
        assert!(check(0, &bb0, led, h('b', 3), R0, &occ, Some("a")).ok());
        // A part on a missing breadboard is skipped, not a panic.
        on1.origin.0 = 9;
        assert_eq!(occupancy(&boards, &[on1], &l).len(), 0);
    }

    #[test]
    fn same_strip_is_warning_not_error() {
        let l = lib();
        let bb = Breadboard::full();
        // LED rotated 90: b3 and c3 are the same 5-hole strip.
        let c = check(
            0,
            &bb,
            l.get("led").unwrap(),
            h('b', 3),
            R90,
            &Occupancy::new(),
            None,
        );
        assert!(c.ok());
        assert_eq!(c.warnings.len(), 1);
        let c = check(
            0,
            &bb,
            l.get("led").unwrap(),
            h('b', 3),
            R0,
            &Occupancy::new(),
            None,
        );
        assert!(c.warnings.is_empty());
    }

    #[test]
    fn jumper_spans_three_columns() {
        assert_eq!(
            holes("jumper", h('a', 1), R0).unwrap(),
            [h('a', 1), h('a', 4)]
        );
    }

    #[test]
    fn geometry_and_hit_tests() {
        let l = lib();
        let g = Geom::of(l.get("resistor").unwrap(), R0);
        assert!(g.contains((5.0, 0.0)) && !g.contains((5.0, 5.0)));
        let g = Geom::of(l.get("resistor").unwrap(), R90);
        assert!(g.contains((0.0, 5.0)) && !g.contains((5.0, 0.0)));
        assert!((dist_to_segment((5.0, 3.0), (0.0, 0.0), (10.0, 0.0)) - 3.0).abs() < 1e-9);
        assert!((dist_to_segment((20.0, 0.0), (0.0, 0.0), (10.0, 0.0)) - 10.0).abs() < 1e-9);
        assert_eq!(
            dist_to_segment((1.0, 1.0), (0.0, 0.0), (0.0, 0.0)),
            2f64.sqrt()
        );
    }

    #[test]
    fn ground_parts_snap_collide_and_ignore_breadboard_occupancy() {
        let l = lib();
        let bat = l.get("battery-9v").unwrap();
        assert!((snap_ground(3.5) - 2.54).abs() < 1e-9);
        assert!((snap_ground(-3.5) + 2.54).abs() < 1e-9);
        let boards = [BreadboardSpec::new(0, BreadboardPreset::Full)
            .at(pinboard_core::circuit::GridPos::new(30, 0), 0)];
        let mut parts = vec![PlacedPart::on_ground("b1", "battery-9v", 0.0, 100.0, R0)];
        let blockers = ground_blockers((68.6, 53.3), &boards, &parts, &l, None);
        // board, one breadboard, one free part
        assert_eq!(blockers.len(), 3);
        // Far from everything: fits; on the board, on the breadboard and on b1: refused.
        assert!(ground_check(bat, (200.0, 200.0), R0, &blockers).is_none());
        assert_eq!(ground_check(bat, (10.0, 10.0), R0, &blockers), Some(0));
        assert_eq!(ground_check(bat, (100.0, 10.0), R0, &blockers), Some(1));
        assert_eq!(ground_check(bat, (5.08, 100.0), R0, &blockers), Some(2));
        // Moving b1 itself ignores its own box; touching boxes are fine.
        let own = ground_blockers((68.6, 53.3), &boards, &parts, &l, Some("b1"));
        assert!(ground_check(bat, (0.0, 100.0), R0, &own).is_none());
        let r = ground_rect(bat, (0.0, 100.0), R0);
        let touch = (r.2, r.1, r.2 + 5.0, r.3);
        assert!(!rects_overlap(r, touch));
        // All four rotations stay a valid box; a rotated box is not wider than tall by the same.
        for rot in [R0, R90, R180, R270] {
            let b = ground_rect(bat, (0.0, 0.0), rot);
            assert!(b.2 > b.0 && b.3 > b.1);
        }
        // Ground parts never take breadboard holes.
        parts.push(PlacedPart::new("led1", "led", h('b', 3), R0));
        let occ = occupancy(&boards, &parts, &l);
        assert_eq!(occ.len(), 2);
    }
}
