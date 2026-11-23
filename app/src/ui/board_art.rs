//! Draws a `BoardArt` (real-board picture) with the egui painter. The art is tessellated once into
//! triangles in mm (egui-free, unit-tested below); each frame only maps the visible primitives to
//! screen coordinates and submits one mesh.
use crate::view::{Mm, View};
use egui::epaint::{Mesh, TextShape, Vertex, WHITE_UV};
use egui::{Color32, FontId, Pos2, Rect};
use pinboard_core::art::{arc_points, ArtLabel, BoardArt, ColorRole, LayerKind, Shape};
use pinboard_core::board::Board;
use std::sync::OnceLock;

/// Text smaller than this many pixels is not drawn.
const MIN_TEXT_PX: f32 = 4.0;
/// Primitives smaller than this many pixels on both axes are skipped.
const MIN_PRIM_PX: f32 = 0.4;

/// One drawable primitive: a range of vertices/indices of `Tess` plus its mm bounds.
#[derive(Debug, Clone)]
pub struct Prim {
    pub role: ColorRole,
    /// `[x0, y0, x1, y1]` in mm.
    pub bounds: [f32; 4],
    pub verts: std::ops::Range<usize>,
    /// Indices into `Tess::verts` (global).
    pub idx: std::ops::Range<usize>,
}

#[derive(Debug, Clone, Default)]
pub struct Tess {
    pub verts: Vec<[f32; 2]>,
    pub idx: Vec<u32>,
    pub prims: Vec<Prim>,
}

fn area2(a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

/// Ear-clipping triangulation of a simple polygon (any winding, may be concave). Returns index
/// triples into `pts`. Degenerate input yields fewer triangles instead of failing.
pub fn triangulate(pts: &[[f64; 2]]) -> Vec<[usize; 3]> {
    let n = pts.len();
    if n < 3 {
        return Vec::new();
    }
    let mut idx: Vec<usize> = (0..n).collect();
    let signed: f64 = (0..n)
        .map(|i| {
            let (a, b) = (pts[i], pts[(i + 1) % n]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum();
    if signed < 0.0 {
        idx.reverse();
    }
    let mut out = Vec::with_capacity(n - 2);
    while idx.len() > 3 {
        let m = idx.len();
        let ear = (0..m).find(|&i| {
            let (a, b, c) = (idx[(i + m - 1) % m], idx[i], idx[(i + 1) % m]);
            if area2(pts[a], pts[b], pts[c]) <= 1e-12 {
                return false;
            }
            !idx.iter().any(|&p| {
                if p == a || p == b || p == c {
                    return false;
                }
                let q = pts[p];
                area2(pts[a], pts[b], q) >= -1e-12
                    && area2(pts[b], pts[c], q) >= -1e-12
                    && area2(pts[c], pts[a], q) >= -1e-12
            })
        });
        match ear {
            Some(i) => {
                out.push([idx[(i + m - 1) % m], idx[i], idx[(i + 1) % m]]);
                idx.remove(i);
            }
            None => {
                // Degenerate (collinear or self-touching): drop one vertex and go on.
                idx.remove(0);
            }
        }
    }
    if idx.len() == 3 && area2(pts[idx[0]], pts[idx[1]], pts[idx[2]]).abs() > 1e-12 {
        out.push([idx[0], idx[1], idx[2]]);
    }
    out
}

impl Tess {
    fn add(&mut self, role: ColorRole, pts: &[[f64; 2]], tris: &[[usize; 3]], pad: f64) {
        if tris.is_empty() {
            return;
        }
        let (v0, i0) = (self.verts.len(), self.idx.len());
        let mut b = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        for p in pts {
            let q = [p[0] as f32, p[1] as f32];
            b = [
                b[0].min(q[0]),
                b[1].min(q[1]),
                b[2].max(q[0]),
                b[3].max(q[1]),
            ];
            self.verts.push(q);
        }
        for t in tris {
            self.idx.extend(t.iter().map(|&i| (v0 + i) as u32));
        }
        let pad = pad as f32;
        self.prims.push(Prim {
            role,
            bounds: [b[0] - pad, b[1] - pad, b[2] + pad, b[3] + pad],
            verts: v0..self.verts.len(),
            idx: i0..self.idx.len(),
        });
    }

    fn polygon(&mut self, role: ColorRole, pts: &[[f64; 2]]) {
        let t = triangulate(pts);
        self.add(role, pts, &t, 0.0);
    }

    fn convex_fan(&mut self, role: ColorRole, pts: &[[f64; 2]]) {
        let t: Vec<[usize; 3]> = (1..pts.len().saturating_sub(1))
            .map(|i| [0, i, i + 1])
            .collect();
        self.add(role, pts, &t, 0.0);
    }

    fn line(&mut self, role: ColorRole, a: [f64; 2], b: [f64; 2], width: f64) {
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let len = dx.hypot(dy);
        if len < 1e-9 {
            return;
        }
        let (nx, ny) = (-dy / len * width / 2.0, dx / len * width / 2.0);
        let q = [
            [a[0] + nx, a[1] + ny],
            [b[0] + nx, b[1] + ny],
            [b[0] - nx, b[1] - ny],
            [a[0] - nx, a[1] - ny],
        ];
        self.add(role, &q, &[[0, 1, 2], [0, 2, 3]], 0.0);
    }

    pub fn shape(&mut self, s: &Shape) {
        match s {
            Shape::Rect {
                x0,
                y0,
                x1,
                y1,
                color,
            } => {
                let q = [[*x0, *y0], [*x1, *y0], [*x1, *y1], [*x0, *y1]];
                self.add(*color, &q, &[[0, 1, 2], [0, 2, 3]], 0.0);
            }
            Shape::RoundedRect {
                x0,
                y0,
                x1,
                y1,
                radius,
                color,
            } => {
                self.convex_fan(*color, &rounded_rect_points(*x0, *y0, *x1, *y1, *radius));
            }
            Shape::Circle { x, y, r, color } => {
                let n = if *r > 1.0 { 28 } else { 14 };
                let pts: Vec<[f64; 2]> = (0..n)
                    .map(|i| {
                        let a = std::f64::consts::TAU * i as f64 / n as f64;
                        [x + r * a.cos(), y + r * a.sin()]
                    })
                    .collect();
                self.convex_fan(*color, &pts);
            }
            Shape::Line {
                x0,
                y0,
                x1,
                y1,
                width,
                color,
            } => self.line(*color, [*x0, *y0], [*x1, *y1], *width),
            Shape::Polygon { points, color } => self.polygon(*color, points),
            Shape::Arc {
                x,
                y,
                r,
                start_deg,
                sweep_deg,
                width,
                color,
            } => {
                for w in arc_points(*x, *y, *r, *start_deg, *sweep_deg).windows(2) {
                    self.line(*color, w[0], w[1], *width);
                }
            }
        }
    }
}

/// Outline of a rounded rectangle (clockwise on screen), 4 segments per corner.
pub fn rounded_rect_points(x0: f64, y0: f64, x1: f64, y1: f64, radius: f64) -> Vec<[f64; 2]> {
    let (x0, x1) = (x0.min(x1), x0.max(x1));
    let (y0, y1) = (y0.min(y1), y0.max(y1));
    let r = radius.min((x1 - x0) / 2.0).min((y1 - y0) / 2.0).max(0.0);
    if r < 0.02 {
        return vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
    }
    let mut pts = Vec::with_capacity(20);
    for (cx, cy, a0) in [
        (x1 - r, y0 + r, -90.0),
        (x1 - r, y1 - r, 0.0),
        (x0 + r, y1 - r, 90.0),
        (x0 + r, y0 + r, 180.0),
    ] {
        for k in 0..=4 {
            let a = f64::to_radians(a0 + 90.0 * k as f64 / 4.0);
            pts.push([cx + r * a.cos(), cy + r * a.sin()]);
        }
    }
    pts
}

/// Tessellate in draw order: non-copper layers, components, copper layers.
pub fn tessellate(art: &BoardArt) -> Tess {
    let mut t = Tess::default();
    let copper = |l: &&pinboard_core::art::ArtLayer| l.kind == LayerKind::Copper;
    for l in art.layers.iter().filter(|l| !copper(l)) {
        l.shapes.iter().for_each(|s| t.shape(s));
    }
    for c in &art.components {
        c.shapes.iter().for_each(|s| t.shape(s));
    }
    for l in art.layers.iter().filter(copper) {
        l.shapes.iter().for_each(|s| t.shape(s));
    }
    t
}

/// Theme mapping of a role. `Hole` is the canvas background.
pub fn role_color(role: ColorRole, bg: Color32) -> Color32 {
    let c = Color32::from_rgb;
    match role {
        ColorRole::PcbTeal => c(0, 135, 143),
        ColorRole::Copper => c(184, 115, 51),
        ColorRole::SilkWhite => c(240, 244, 244),
        ColorRole::PadGold => c(212, 175, 55),
        ColorRole::ChipBlack => c(28, 28, 28),
        ColorRole::Metal => c(185, 188, 192),
        ColorRole::ConnectorBlack => c(43, 43, 43),
        ColorRole::LedRed => c(224, 48, 48),
        ColorRole::LedYellow => c(232, 192, 32),
        ColorRole::LedGreen => c(48, 192, 80),
        ColorRole::CapacitorTan => c(184, 152, 104),
        ColorRole::ResistorBody => c(106, 90, 72),
        ColorRole::Hole => bg,
    }
}

/// Screen point (relative to the canvas, plus `min`) of an art point; `origin` is the board
/// origin in mm.
pub fn art_to_screen(v: &View, min: Pos2, origin: Mm, p: [f32; 2]) -> Pos2 {
    let s = v.to_screen((origin.0 + p[0] as f64, origin.1 + p[1] as f64));
    Pos2::new(s.0 + min.x, s.1 + min.y)
}

/// Where and how to draw a label: `(top_left, font_px, clockwise_angle_rad)`; `None` if it is too
/// small to read. The label anchor is its baseline-left corner.
pub fn label_layout(l: &ArtLabel, v: &View, min: Pos2, origin: Mm) -> Option<(Pos2, f32, f32)> {
    let px = (l.size_mm as f32) * v.scale * 1.2;
    if px < MIN_TEXT_PX {
        return None;
    }
    let anchor = art_to_screen(v, min, origin, [l.x_mm as f32, l.y_mm as f32]);
    let angle = -(l.rotation_deg as f32).to_radians();
    let up = px * 0.85; // baseline to top of the line box
    let (s, c) = angle.sin_cos();
    // Rotate the vector (0, -up) by `angle` around the anchor.
    let top_left = Pos2::new(anchor.x + up * s, anchor.y - up * c);
    Some((top_left, px, angle))
}

struct Prepared {
    art: BoardArt,
    tess: Tess,
}

fn prepare(json: &str) -> Option<Prepared> {
    let art = BoardArt::from_json_str(json).ok()?;
    let tess = tessellate(&art);
    Some(Prepared { art, tess })
}

fn art_for(board: &Board) -> Option<&'static Prepared> {
    static UNO: OnceLock<Option<Prepared>> = OnceLock::new();
    static MEGA: OnceLock<Option<Prepared>> = OnceLock::new();
    if board.name.to_ascii_lowercase().contains("mega") {
        MEGA.get_or_init(|| prepare(include_str!("../../../boards/mega2560/art.json")))
            .as_ref()
    } else if board.name.to_ascii_lowercase().contains("uno") {
        UNO.get_or_init(|| prepare(include_str!("../../../boards/uno/art.json")))
            .as_ref()
    } else {
        None
    }
}

/// Draw the art of `board` with its top-left corner at `origin` (mm). `bg` is the canvas
/// background (for cut-outs). Returns false when this board has no art (caller draws a fallback).
pub fn draw(
    p: &egui::Painter,
    v: &View,
    min: Pos2,
    clip: Rect,
    board: &Board,
    origin: Mm,
    bg: Color32,
) -> bool {
    let Some(pr) = art_for(board) else {
        return false;
    };
    let (art, tess) = (&pr.art, &pr.tess);
    let whole = Rect::from_two_pos(
        art_to_screen(v, min, origin, [-10.0, -10.0]),
        art_to_screen(
            v,
            min,
            origin,
            [art.width_mm as f32 + 10.0, art.height_mm as f32 + 10.0],
        ),
    );
    if !whole.intersects(clip) {
        return true;
    }
    let mut mesh = Mesh::default();
    let cull = clip.expand(2.0);
    for pr in &tess.prims {
        let a = art_to_screen(v, min, origin, [pr.bounds[0], pr.bounds[1]]);
        let b = art_to_screen(v, min, origin, [pr.bounds[2], pr.bounds[3]]);
        if (b.x - a.x) < MIN_PRIM_PX && (b.y - a.y) < MIN_PRIM_PX {
            continue;
        }
        if !Rect::from_min_max(a, b).intersects(cull) {
            continue;
        }
        let color = role_color(pr.role, bg);
        let base = mesh.vertices.len() as u32;
        for q in &tess.verts[pr.verts.clone()] {
            mesh.vertices.push(Vertex {
                pos: art_to_screen(v, min, origin, *q),
                uv: WHITE_UV,
                color,
            });
        }
        let first = pr.verts.start as u32;
        mesh.indices
            .extend(tess.idx[pr.idx.clone()].iter().map(|i| i - first + base));
    }
    p.add(egui::Shape::mesh(mesh));
    for l in &art.labels {
        let Some((pos, px, angle)) = label_layout(l, v, min, origin) else {
            continue;
        };
        if !cull.expand(60.0).contains(pos) {
            continue;
        }
        let galley = p.layout_no_wrap(
            l.text.clone(),
            FontId::proportional(px),
            role_color(l.color_role, bg),
        );
        p.add(TextShape::new(pos, galley, role_color(l.color_role, bg)).with_angle(angle));
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tri_area(pts: &[[f64; 2]], t: &[usize; 3]) -> f64 {
        area2(pts[t[0]], pts[t[1]], pts[t[2]]).abs() / 2.0
    }

    fn shoelace(pts: &[[f64; 2]]) -> f64 {
        let n = pts.len();
        ((0..n)
            .map(|i| pts[i][0] * pts[(i + 1) % n][1] - pts[(i + 1) % n][0] * pts[i][1])
            .sum::<f64>())
        .abs()
            / 2.0
    }

    #[test]
    fn triangulates_square_both_windings() {
        let mut sq = vec![[0.0, 0.0], [2.0, 0.0], [2.0, 2.0], [0.0, 2.0]];
        for _ in 0..2 {
            let t = triangulate(&sq);
            assert_eq!(t.len(), 2);
            let a: f64 = t.iter().map(|t| tri_area(&sq, t)).sum();
            assert!((a - 4.0).abs() < 1e-9);
            sq.reverse();
        }
    }

    #[test]
    fn triangulates_concave_l_shape() {
        let l = vec![
            [0.0, 0.0],
            [3.0, 0.0],
            [3.0, 1.0],
            [1.0, 1.0],
            [1.0, 3.0],
            [0.0, 3.0],
        ];
        let t = triangulate(&l);
        assert_eq!(t.len(), 4);
        let a: f64 = t.iter().map(|t| tri_area(&l, t)).sum();
        assert!((a - 5.0).abs() < 1e-9, "area {a}");
    }

    #[test]
    fn real_art_outline_is_triangulated_fully() {
        let pr = prepare(include_str!("../../../boards/uno/art.json")).unwrap();
        let Some(Shape::Polygon { points, .. }) = pr.art.layers[0].shapes.first() else {
            panic!("first shape is the outline");
        };
        let t = triangulate(points);
        let a: f64 = t.iter().map(|t| tri_area(points, t)).sum();
        assert!(
            (a - shoelace(points)).abs() < 1e-6,
            "{a} vs {}",
            shoelace(points)
        );
    }

    #[test]
    fn tessellation_indices_are_valid_for_both_boards() {
        for json in [
            include_str!("../../../boards/uno/art.json"),
            include_str!("../../../boards/mega2560/art.json"),
        ] {
            let pr = prepare(json).unwrap();
            assert!(!pr.tess.prims.is_empty());
            for p in &pr.tess.prims {
                assert!(p.verts.end <= pr.tess.verts.len());
                for i in &pr.tess.idx[p.idx.clone()] {
                    assert!(p.verts.contains(&(*i as usize)));
                }
                assert!(p.bounds.iter().all(|v| v.is_finite()));
            }
            assert_eq!(pr.tess.idx.len() % 3, 0);
        }
    }

    #[test]
    fn rounded_rect_stays_inside_and_has_corners() {
        let p = rounded_rect_points(0.0, 0.0, 10.0, 4.0, 1.0);
        assert_eq!(p.len(), 20);
        assert!(p
            .iter()
            .all(|q| (0.0..=10.0).contains(&q[0]) && (0.0..=4.0).contains(&q[1])));
        assert_eq!(rounded_rect_points(0.0, 0.0, 10.0, 4.0, 0.0).len(), 4);
    }

    #[test]
    fn shape_to_screen_applies_origin_scale_and_min() {
        let v = View {
            origin: (10.0, 20.0),
            scale: 4.0,
        };
        let p = art_to_screen(&v, Pos2::new(100.0, 200.0), (5.0, 1.0), [2.0, 3.0]);
        assert_eq!((p.x, p.y), (100.0 + 10.0 + 28.0, 200.0 + 20.0 + 16.0));
    }

    fn label(rot: f64, size: f64) -> ArtLabel {
        ArtLabel {
            text: "A".into(),
            x_mm: 10.0,
            y_mm: 10.0,
            size_mm: size,
            rotation_deg: rot,
            color_role: ColorRole::SilkWhite,
        }
    }

    #[test]
    fn tiny_text_is_hidden_and_big_text_is_shown() {
        let v = View {
            origin: (0.0, 0.0),
            scale: 1.0,
        };
        assert!(label_layout(&label(0.0, 1.0), &v, Pos2::ZERO, (0.0, 0.0)).is_none());
        let v = View { scale: 8.0, ..v };
        assert!(label_layout(&label(0.0, 1.0), &v, Pos2::ZERO, (0.0, 0.0)).is_some());
    }

    #[test]
    fn label_rotation_is_counter_clockwise_on_screen() {
        let v = View {
            origin: (0.0, 0.0),
            scale: 10.0,
        };
        let (tl0, px, a0) = label_layout(&label(0.0, 1.0), &v, Pos2::ZERO, (0.0, 0.0)).unwrap();
        assert_eq!(a0, 0.0);
        assert!(
            tl0.y < 100.0 && (tl0.x - 100.0).abs() < 1e-4,
            "top is above baseline"
        );
        let (tl90, _, a90) = label_layout(&label(90.0, 1.0), &v, Pos2::ZERO, (0.0, 0.0)).unwrap();
        assert!((a90 + std::f32::consts::FRAC_PI_2).abs() < 1e-6);
        // Text reading upward: its "top" is to the left of the baseline (-x).
        assert!(
            tl90.x < 100.0 && (tl90.y - 100.0).abs() < 1e-3,
            "{tl90:?} px {px}"
        );
    }
}
