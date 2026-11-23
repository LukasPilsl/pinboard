//! Canvas geometry: mm <-> screen transform, pin/hole positions and hit testing.
//! No egui types: screen points are plain `(f32, f32)` relative to the canvas top-left.
use pinboard_core::board::{Board, Header};
use pinboard_core::circuit::breadboard::{Breadboard, Hole, Polarity, RailSide};
use pinboard_core::circuit::grid::PITCH_MM;
use pinboard_core::circuit::netlist::Node;

pub type Pt = (f32, f32);
pub type Mm = (f64, f64);

/// Zoom limits in screen pixels per mm.
pub const MIN_SCALE: f32 = 0.3;
pub const MAX_SCALE: f32 = 300.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct View {
    /// Screen position of mm (0, 0).
    pub origin: Pt,
    /// Pixels per mm.
    pub scale: f32,
}

impl Default for View {
    fn default() -> Self {
        View {
            origin: (20.0, 20.0),
            scale: 4.0,
        }
    }
}

impl View {
    /// Replace non-finite state by defaults and clamp the scale.
    fn sanitize(&mut self) {
        let d = View::default();
        if !self.origin.0.is_finite() || !self.origin.1.is_finite() {
            self.origin = d.origin;
        }
        self.scale = if self.scale.is_finite() {
            self.scale.clamp(MIN_SCALE, MAX_SCALE)
        } else {
            d.scale
        };
    }

    pub fn to_screen(self, mm: Mm) -> Pt {
        (
            (mm.0 * self.scale as f64) as f32 + self.origin.0,
            (mm.1 * self.scale as f64) as f32 + self.origin.1,
        )
    }

    pub fn to_mm(self, p: Pt) -> Mm {
        (
            (p.0 - self.origin.0) as f64 / self.scale as f64,
            (p.1 - self.origin.1) as f64 / self.scale as f64,
        )
    }

    /// Pixels between two neighbouring holes.
    pub fn pitch_px(&self) -> f32 {
        self.scale * PITCH_MM as f32
    }

    pub fn pan(&mut self, dx: f32, dy: f32) {
        if dx.is_finite() && dy.is_finite() {
            self.origin = (self.origin.0 + dx, self.origin.1 + dy);
        }
        self.sanitize();
    }

    /// Multiply the zoom by `factor`; the mm point under `cursor` stays under it.
    pub fn zoom_at(&mut self, factor: f32, cursor: Pt) {
        self.sanitize();
        if !factor.is_finite() || factor <= 0.0 || !cursor.0.is_finite() || !cursor.1.is_finite() {
            return;
        }
        let mm = self.to_mm(cursor);
        self.scale = (self.scale * factor).clamp(MIN_SCALE, MAX_SCALE);
        self.origin = (
            cursor.0 - (mm.0 * self.scale as f64) as f32,
            cursor.1 - (mm.1 * self.scale as f64) as f32,
        );
    }

    /// Fit the mm box `(x0, y0, x1, y1)` into a viewport of `size` pixels with a margin.
    pub fn fit(&mut self, bounds: (f64, f64, f64, f64), size: Pt, margin: f32) {
        let (w, h) = (bounds.2 - bounds.0, bounds.3 - bounds.1);
        let (vw, vh) = (size.0 - 2.0 * margin, size.1 - 2.0 * margin);
        if !(w.is_finite() && h.is_finite() && w > 0.0 && h > 0.0 && vw > 1.0 && vh > 1.0) {
            return;
        }
        let s = (vw as f64 / w).min(vh as f64 / h) as f32;
        self.scale = if s.is_finite() {
            s.clamp(MIN_SCALE, MAX_SCALE)
        } else {
            4.0
        };
        let (cx, cy) = ((bounds.0 + bounds.2) / 2.0, (bounds.1 + bounds.3) / 2.0);
        self.origin = (
            size.0 / 2.0 - (cx * self.scale as f64) as f32,
            size.1 / 2.0 - (cy * self.scale as f64) as f32,
        );
    }
}

/// Auto-fit bookkeeping: when the canvas view should be refitted to the content.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AutoFit {
    /// The user panned or zoomed since the last fit; do not refit on resize.
    pub user_moved: bool,
    key: Option<String>,
    size: Option<Pt>,
}

impl AutoFit {
    /// Smallest viewport side (px) worth fitting into.
    pub const MIN_SIDE: f32 = 50.0;

    /// Forget the last fit and the manual-move flag (Fit button, project load, demo).
    pub fn reset(&mut self) {
        *self = AutoFit::default();
    }

    /// Pan or zoom input happened.
    pub fn mark_moved(&mut self) {
        self.user_moved = true;
    }

    /// Whether to fit now for content `key` (board name) and viewport `size`.
    pub fn needs_fit(&self, key: &str, size: Pt) -> bool {
        if !(size.0.is_finite() && size.1.is_finite())
            || size.0 <= Self::MIN_SIDE
            || size.1 <= Self::MIN_SIDE
        {
            return false;
        }
        if self.key.as_deref() != Some(key) || self.size.is_none() {
            return true;
        }
        let moved_size = self
            .size
            .is_some_and(|s| (s.0 - size.0).abs() > 1.0 || (s.1 - size.1).abs() > 1.0);
        moved_size && !self.user_moved
    }

    /// Record that a fit was done.
    pub fn mark_fitted(&mut self, key: &str, size: Pt) {
        self.key = Some(key.to_string());
        self.size = Some(size);
        self.user_moved = false;
    }
}

/// Margin in px for a ~5% border around the content.
pub fn fit_margin(size: Pt) -> f32 {
    let m = size.0.min(size.1) * 0.05;
    if m.is_finite() {
        m.max(0.0)
    } else {
        16.0
    }
}

// ---------------------------------------------------------------- header pins

/// Position of `header.pins[i]` in screen-style mm (Y down), per docs/board-format.md.
/// `board_origin` is the board's top-left in mm, `height_mm` the board height.
pub fn header_pin_mm(header: &Header, i: usize, board_origin: Mm, height_mm: f64) -> Mm {
    let n = header.cols.unwrap_or(header.pins.len() as u32).max(1) as f64;
    let (x, y) = if header.rows == Some(2) {
        let k = (i / 2) as f64;
        let dx = if i.is_multiple_of(2) { -1.27 } else { 1.27 };
        (
            header.x_mm + dx,
            header.y_mm + (n - 1.0) / 2.0 * PITCH_MM - PITCH_MM * k,
        )
    } else {
        (
            header.x_mm + (i as f64 - (n - 1.0) / 2.0) * PITCH_MM,
            header.y_mm,
        )
    };
    (board_origin.0 + x, board_origin.1 + height_mm - y)
}

/// A header pin under or near a point.
#[derive(Debug, Clone, PartialEq)]
pub struct PinHit {
    pub header: usize,
    pub index: usize,
    pub name: String,
    pub mm: Mm,
}

/// All pins of the board with their mm positions (headers without `pins` are skipped).
pub fn board_pins(board: &Board, board_origin: Mm) -> Vec<PinHit> {
    let Some(l) = board.layout.as_ref() else {
        return Vec::new();
    };
    let mut v = Vec::new();
    for (hi, h) in l.headers.iter().enumerate() {
        for (i, name) in h.pins.iter().enumerate() {
            v.push(PinHit {
                header: hi,
                index: i,
                name: name.clone(),
                mm: header_pin_mm(h, i, board_origin, l.height_mm),
            });
        }
    }
    v
}

/// Position of the first header pin called `name` (e.g. "D13").
pub fn board_pin_mm(board: &Board, board_origin: Mm, name: &str) -> Option<Mm> {
    board_pins(board, board_origin)
        .into_iter()
        .find(|p| p.name == name)
        .map(|p| p.mm)
}

/// Closest header pin within `radius_px` of `screen`.
pub fn nearest_header_pin(
    view: &View,
    board: &Board,
    board_origin: Mm,
    screen: Pt,
    radius_px: f32,
) -> Option<PinHit> {
    board_pins(board, board_origin)
        .into_iter()
        .filter_map(|p| {
            let s = view.to_screen(p.mm);
            let d = dist(s, screen);
            (d <= radius_px).then_some((d, p))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, p)| p)
}

// ---------------------------------------------------------------- breadboard holes

/// A hole of breadboard `breadboard`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HoleId {
    pub breadboard: usize,
    pub hole: Hole,
}

/// Inverse of `Breadboard::hole_cell`.
pub fn hole_at_cell(bb: &Breadboard, cx: i64, cy: i64) -> Option<Hole> {
    let h = match cy {
        3..=7 => Hole::strip((b'a' + (cy - 3) as u8) as char, u32::try_from(cx).ok()?),
        10..=14 => Hole::strip((b'f' + (cy - 10) as u8) as char, u32::try_from(cx).ok()?),
        0 | 1 | 16 | 17 => {
            let off = (bb.rows.saturating_sub(bb.rail_len) / 2) as i64;
            let (side, polarity) = match cy {
                0 => (RailSide::Top, Polarity::Plus),
                1 => (RailSide::Top, Polarity::Minus),
                16 => (RailSide::Bottom, Polarity::Minus),
                _ => (RailSide::Bottom, Polarity::Plus),
            };
            Hole::rail(side, polarity, u32::try_from(cx - off - 1).ok()?)
        }
        _ => return None,
    };
    bb.contains(h).then_some(h)
}

/// Hole position in mm given the breadboard origin in mm.
pub fn hole_mm(bb: &Breadboard, origin: Mm, h: Hole) -> Option<Mm> {
    bb.hole_mm(h).map(|(x, y)| (origin.0 + x, origin.1 + y))
}

/// Closest hole within `radius_px` of `screen`.
pub fn nearest_hole(
    view: &View,
    bb: &Breadboard,
    breadboard: usize,
    origin: Mm,
    screen: Pt,
    radius_px: f32,
) -> Option<HoleId> {
    let mm = view.to_mm(screen);
    let (lx, ly) = ((mm.0 - origin.0) / PITCH_MM, (mm.1 - origin.1) / PITCH_MM);
    if !lx.is_finite() || !ly.is_finite() || lx.abs() > 1e7 || ly.abs() > 1e7 {
        return None;
    }
    let (rx, ry) = (lx.round() as i64, ly.round() as i64);
    let mut best: Option<(f32, Hole)> = None;
    for cy in ry - 1..=ry + 1 {
        for cx in rx - 1..=rx + 1 {
            let Some(h) = hole_at_cell(bb, cx, cy) else {
                continue;
            };
            let s = view.to_screen((
                origin.0 + cx as f64 * PITCH_MM,
                origin.1 + cy as f64 * PITCH_MM,
            ));
            let d = dist(s, screen);
            if d <= radius_px && best.is_none_or(|(bd, _)| d < bd) {
                best = Some((d, h));
            }
        }
    }
    best.map(|(_, hole)| HoleId { breadboard, hole })
}

/// "a5", "top + 12", "bottom - 3".
pub fn hole_label(h: Hole) -> String {
    match h {
        Hole::Strip { col, row } => format!("{col}{row}"),
        Hole::Rail {
            side,
            polarity,
            index,
        } => format!(
            "{} {} {}",
            if side == RailSide::Top {
                "top"
            } else {
                "bottom"
            },
            if polarity == Polarity::Plus { "+" } else { "-" },
            index + 1
        ),
    }
}

/// Position of a wire endpoint in mm (`None` for component pins, drawn later).
pub fn node_mm(
    node: &Node,
    board: &Board,
    board_origin: Mm,
    bb: &Breadboard,
    bb_origin: Mm,
) -> Option<Mm> {
    match node {
        Node::Hole {
            breadboard: 0,
            hole,
        } => hole_mm(bb, bb_origin, *hole),
        Node::BoardPin(name) => board_pin_mm(board, board_origin, name),
        _ => None,
    }
}

fn dist(a: Pt, b: Pt) -> f32 {
    ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn load(n: &str) -> Board {
        Board::load(format!(
            "{}/../boards/{n}/board.toml",
            env!("CARGO_MANIFEST_DIR")
        ))
        .unwrap()
    }

    #[test]
    fn autofit_sequence() {
        let mut a = AutoFit::default();
        assert!(!a.needs_fit("uno", (0.0, 0.0)));
        assert!(!a.needs_fit("uno", (f32::NAN, 500.0)));
        assert!(a.needs_fit("uno", (800.0, 600.0)));
        a.mark_fitted("uno", (800.0, 600.0));
        assert!(!a.needs_fit("uno", (800.0, 600.0)));
        assert!(a.needs_fit("uno", (1000.0, 700.0)), "resize refits");
        assert!(a.needs_fit("mega", (800.0, 600.0)), "board switch refits");
        a.mark_moved();
        assert!(!a.needs_fit("uno", (1000.0, 700.0)), "user moved: no refit");
        assert!(
            a.needs_fit("mega", (800.0, 600.0)),
            "board switch overrides"
        );
        a.mark_fitted("uno", (800.0, 600.0));
        assert!(!a.user_moved);
        a.mark_moved();
        a.reset();
        assert!(a.needs_fit("uno", (800.0, 600.0)));
        assert!(!a.user_moved);
    }

    #[test]
    fn fit_zero_viewport_is_safe() {
        let mut v = View::default();
        let before = v;
        v.fit((0.0, 0.0, 100.0, 50.0), (0.0, 0.0), fit_margin((0.0, 0.0)));
        assert_eq!(v, before);
        v.fit(
            (0.0, 0.0, 100.0, 50.0),
            (1000.0, 500.0),
            fit_margin((1000.0, 500.0)),
        );
        assert!(v.scale > 5.0 && v.scale <= MAX_SCALE);
    }

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-3
    }

    fn pin(b: &Board, h: &str, i: usize) -> Mm {
        let l = b.layout.as_ref().unwrap();
        let hd = l.headers.iter().find(|x| x.name == h).unwrap();
        header_pin_mm(hd, i, (0.0, 0.0), l.height_mm)
    }

    #[test]
    fn transform_round_trip() {
        let v = View {
            origin: (13.0, -40.0),
            scale: 7.5,
        };
        let mm = (12.3, 45.6);
        let b = v.to_mm(v.to_screen(mm));
        assert!(close(b.0, mm.0) && close(b.1, mm.1));
    }

    #[test]
    fn zoom_keeps_cursor_point_fixed() {
        let mut v = View::default();
        let c = (321.0, 111.0);
        let before = v.to_mm(c);
        for f in [1.5, 0.7, 3.0, 0.1, 20.0] {
            v.zoom_at(f, c);
            let a = v.to_mm(c);
            assert!(close(a.0, before.0) && close(a.1, before.1), "{f}");
        }
    }

    #[test]
    fn zoom_limits_and_garbage() {
        let mut v = View::default();
        v.zoom_at(1e9, (0.0, 0.0));
        assert_eq!(v.scale, MAX_SCALE);
        v.zoom_at(1e-9, (0.0, 0.0));
        assert_eq!(v.scale, MIN_SCALE);
        let ok = v;
        v.zoom_at(f32::NAN, (1.0, 1.0));
        v.zoom_at(2.0, (f32::INFINITY, 0.0));
        v.pan(f32::NAN, 1.0);
        assert_eq!(v, ok);
        let mut bad = View {
            origin: (f32::NAN, 0.0),
            scale: f32::INFINITY,
        };
        bad.pan(1.0, 1.0);
        assert!(bad.scale.is_finite() && bad.origin.0.is_finite());
        bad.fit((0.0, 0.0, f64::NAN, 1.0), (100.0, 100.0), 5.0);
        bad.fit((0.0, 0.0, 10.0, 10.0), (0.0, 0.0), 5.0);
    }

    #[test]
    fn fit_centres_content() {
        let mut v = View::default();
        v.fit((0.0, 0.0, 100.0, 50.0), (500.0, 400.0), 10.0);
        assert!((v.scale - 4.8).abs() < 1e-4);
        let (cx, cy) = v.to_screen((50.0, 25.0));
        assert!((cx - 250.0).abs() < 0.01 && (cy - 200.0).abs() < 0.01);
    }

    #[test]
    fn uno_header_pins_match_documented_values() {
        let u = load("uno");
        let h = u.layout.as_ref().unwrap().height_mm;
        let p = pin(&u, "POWER", 0);
        assert!(close(p.0, 27.94) && close(p.1, h - 2.54));
        assert!(close(pin(&u, "POWER", 7).0, 45.72));
        // IOH: SCL = pins[0] at 18.796, D8 = pins[9] at 41.656.
        assert!(close(pin(&u, "IOH", 0).0, 18.796));
        let d8 = board_pin_mm(&u, (0.0, 0.0), "D8").unwrap();
        assert!(close(d8.0, 41.656) && close(d8.1, h - 50.8));
    }

    #[test]
    fn mega_headers_match_documented_values() {
        let m = load("mega2560");
        let h = m.layout.as_ref().unwrap().height_mm;
        let a = pin(&m, "XIO", 0);
        assert!(close(a.0, 93.98) && close(a.1, h - 50.8));
        let b = pin(&m, "XIO", 1);
        assert!(close(b.0, 96.52) && close(b.1, h - 50.8));
        let c = pin(&m, "XIO", 34);
        assert!(close(c.0, 93.98) && close(c.1, h - 7.62));
        let d = pin(&m, "XIO", 35);
        assert!(close(d.0, 96.52) && close(d.1, h - 7.62));
        // JP6: SCL = pins[0] at 18.796, D8 = pins[9] at 41.656.
        assert!(close(pin(&m, "JP6", 0).0, 18.796));
        assert!(close(pin(&m, "JP6", 9).0, 41.656));
    }

    #[test]
    fn hole_cells_invert() {
        for bb in [
            Breadboard::full(),
            Breadboard::half(),
            Breadboard::full_split(),
        ] {
            for h in bb.holes() {
                let (cx, cy) = bb.hole_cell(h).unwrap();
                assert_eq!(hole_at_cell(&bb, cx as i64, cy as i64), Some(h), "{h:?}");
            }
        }
        let bb = Breadboard::full();
        assert_eq!(hole_at_cell(&bb, 5, 8), None);
        assert_eq!(hole_at_cell(&bb, -3, 4), None);
        assert_eq!(hole_at_cell(&bb, 64, 4), None);
    }

    #[test]
    fn hole_hit_testing_at_several_zooms() {
        let bb = Breadboard::full();
        let origin = (100.0, 20.0);
        for scale in [1.0_f32, 4.0, 12.0, 80.0] {
            let v = View {
                origin: (-30.0, 15.0),
                scale,
            };
            let h = Hole::strip('c', 10);
            let s = v.to_screen(hole_mm(&bb, origin, h).unwrap());
            let r = (v.pitch_px() * 0.4).max(1.0);
            let hit = nearest_hole(&v, &bb, 0, origin, s, r).unwrap();
            assert_eq!(hit.hole, h, "scale {scale}");
            let off = (s.0 + r * 0.5, s.1 - r * 0.5);
            assert_eq!(nearest_hole(&v, &bb, 0, origin, off, r).unwrap().hole, h);
            // Far away from every hole.
            assert!(nearest_hole(&v, &bb, 0, origin, (-9e6, 5.0), r).is_none());
        }
        // The centre gap row (y = 8 cells) has no hole at a zoom where the radius is small.
        let v = View {
            origin: (0.0, 0.0),
            scale: 20.0,
        };
        let gap = v.to_screen((origin.0 + 5.0 * PITCH_MM, origin.1 + 8.0 * PITCH_MM));
        assert!(nearest_hole(&v, &bb, 0, origin, gap, 5.0).is_none());
        assert!(nearest_hole(&v, &bb, 0, origin, (f32::NAN, 1.0), 5.0).is_none());
    }

    #[test]
    fn header_pin_hit_testing() {
        let u = load("uno");
        let v = View {
            origin: (10.0, 10.0),
            scale: 10.0,
        };
        let o = (0.0, 0.0);
        let want = board_pin_mm(&u, o, "D13").unwrap();
        let s = v.to_screen(want);
        let hit = nearest_header_pin(&v, &u, o, (s.0 + 3.0, s.1 + 2.0), 8.0).unwrap();
        assert_eq!(hit.name, "D13");
        assert!(nearest_header_pin(&v, &u, o, (s.0 + 400.0, s.1), 8.0).is_none());
    }

    #[test]
    fn labels() {
        assert_eq!(hole_label(Hole::strip('a', 5)), "a5");
        assert_eq!(
            hole_label(Hole::rail(RailSide::Top, Polarity::Plus, 11)),
            "top + 12"
        );
    }
}
