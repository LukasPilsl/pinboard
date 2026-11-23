//! Canvas panel: board, breadboard and wires to scale, with pan/zoom and hover. The drawing is a
//! thin layer over the tested geometry in `view.rs`.
use super::UiCtx;
use crate::project::Project;
use crate::state::{board_toml, BOARDS};
use crate::view::{self, HoleId, Mm, PinHit, View};
use egui::{Align2, Color32, FontId, Mesh, PointerButton, Pos2, Rect, Sense, Stroke, Vec2};
use pinboard_core::board::Board;
use pinboard_core::circuit::breadboard::{Breadboard, Hole, Polarity, RailSide};
use pinboard_core::circuit::grid::PITCH_MM;

/// Per-session canvas state (not saved).
#[derive(Debug, Clone, Default)]
pub struct CanvasState {
    pub view: View,
    /// Board name the view was last fitted for; refit when it changes.
    fitted_for: Option<String>,
    board: Option<(String, Result<Board, String>)>,
    /// Hole or pin under the pointer, for the future wire tool.
    pub hover_hole: Option<HoleId>,
    pub hover_pin: Option<PinHit>,
}

struct Palette {
    bg: Color32,
    board: Color32,
    header: Color32,
    pad: Color32,
    text: Color32,
    bb_body: Color32,
    bb_edge: Color32,
    hole: Color32,
    gap: Color32,
    plus: Color32,
    minus: Color32,
    hover: Color32,
}

impl Palette {
    fn new(dark: bool, mega: bool) -> Self {
        let rgb = Color32::from_rgb;
        Palette {
            bg: if dark {
                rgb(28, 30, 33)
            } else {
                rgb(236, 238, 240)
            },
            board: match (mega, dark) {
                (false, true) => rgb(0, 105, 112),
                (false, false) => rgb(0, 134, 143),
                (true, true) => rgb(0, 92, 104),
                (true, false) => rgb(8, 120, 134),
            },
            header: rgb(30, 30, 30),
            pad: rgb(214, 180, 90),
            text: if dark {
                rgb(235, 235, 235)
            } else {
                rgb(30, 30, 30)
            },
            bb_body: if dark {
                rgb(200, 198, 190)
            } else {
                rgb(232, 230, 222)
            },
            bb_edge: rgb(140, 138, 130),
            hole: rgb(60, 60, 60),
            gap: rgb(170, 168, 160),
            plus: rgb(214, 48, 48),
            minus: rgb(48, 90, 214),
            hover: rgb(255, 200, 0),
        }
    }
}

fn pos(p: view::Pt, min: Pos2) -> Pos2 {
    Pos2::new(p.0 + min.x, p.1 + min.y)
}

/// Absolute screen position of the board pin `name` (for the wire tool). `rect_min` is the
/// top-left of the canvas rect the view was drawn in.
#[allow(dead_code)] // used by the wire tool (next task)
pub fn pin_screen_pos(
    view: &View,
    rect_min: Pos2,
    project: &Project,
    board: &Board,
    name: &str,
) -> Option<Pos2> {
    view::board_pin_mm(board, project.board_origin_mm(), name)
        .map(|mm| pos(view.to_screen(mm), rect_min))
}

pub fn show(ui: &mut egui::Ui, cx: &mut UiCtx) {
    let st = &mut *cx.state;
    // Keep the loaded board and the project in step with the board selector.
    let want = st.board.clone();
    if st.canvas.board.as_ref().map(|b| &b.0) != Some(&want) {
        let r = Board::load(board_toml(cx.data_dir, &want)).map_err(|e| e.to_string());
        st.canvas.board = Some((want.clone(), r));
    }
    let canvas = &mut st.canvas;
    let board = match canvas.board.as_ref() {
        Some((_, Ok(b))) => b,
        Some((_, Err(e))) => {
            ui.colored_label(ui.visuals().error_fg_color, format!("board {want}: {e}"));
            return;
        }
        None => return,
    };
    if st.project.board != want {
        let keep = std::mem::take(&mut st.project.hex_path);
        st.project = Project::default_for(&want, board);
        st.project.hex_path = keep;
    }
    let project = &st.project;
    let label = BOARDS.iter().find(|b| b.0 == want).map_or(&*want, |b| b.1);

    ui.horizontal(|ui| {
        let fit = ui
            .button("Fit")
            .on_hover_text("Fit board and breadboard in view");
        ui.label(format!("{label}  |  zoom {:.1} px/mm", canvas.view.scale));
        ui.weak("scroll: zoom, right/middle drag or space+drag: pan");
        if fit.clicked() {
            canvas.fitted_for = None;
        }
    });

    let (resp, painter) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
    let rect = resp.rect;
    let min = rect.min;
    if canvas.fitted_for.as_deref() != Some(&want) && rect.width() > 50.0 && rect.height() > 50.0 {
        canvas.view.fit(
            project.bounds_mm(Some(board)),
            (rect.width(), rect.height()),
            16.0,
        );
        canvas.fitted_for = Some(want.clone());
    }

    // Input.
    let space = ui.input(|i| i.key_down(egui::Key::Space));
    if resp.dragged_by(PointerButton::Secondary)
        || resp.dragged_by(PointerButton::Middle)
        || (space && resp.dragged_by(PointerButton::Primary))
    {
        let d = resp.drag_delta();
        canvas.view.pan(d.x, d.y);
    }
    if let Some(p) = resp.hover_pos() {
        let (scroll, pinch) = ui.input(|i| (i.smooth_scroll_delta.y, i.zoom_delta()));
        let f = (scroll * 0.0025).exp() * pinch;
        if f != 1.0 {
            canvas.view.zoom_at(f, (p.x - min.x, p.y - min.y));
        }
    }

    let pal = Palette::new(ui.visuals().dark_mode, want.contains("mega"));
    let painter = painter.with_clip_rect(rect);
    painter.rect_filled(rect, 0.0, pal.bg);
    let v = canvas.view;
    let bb = project.breadboard.build();
    let (bo, bbo) = (project.board_origin_mm(), project.breadboard_origin_mm());
    draw_board(&painter, &v, min, rect, board, bo, &pal);
    draw_breadboard(&painter, &v, min, rect, &bb, bbo, &pal);
    draw_wires(&painter, &v, min, project, board, &bb, &pal);

    // Hover: pins win over holes.
    canvas.hover_hole = None;
    canvas.hover_pin = None;
    if let Some(p) = resp.hover_pos() {
        let local = (p.x - min.x, p.y - min.y);
        let pitch = v.pitch_px();
        let r = (pitch * 0.5).clamp(4.0, 14.0);
        canvas.hover_pin = view::nearest_header_pin(&v, board, bo, local, r);
        if canvas.hover_pin.is_none() && pitch >= 5.0 {
            canvas.hover_hole = view::nearest_hole(&v, &bb, 0, bbo, local, r);
        }
    }
    let ring = Stroke::new(2.0, pal.hover);
    let rr = (v.pitch_px() * 0.45).max(4.0);
    let mut tip = None;
    if let Some(h) = &canvas.hover_pin {
        painter.circle_stroke(pos(v.to_screen(h.mm), min), rr, ring);
        tip = Some(format!("{} ({})", h.name, header_name(board, h.header)));
    } else if let Some(h) = &canvas.hover_hole {
        if let Some(mm) = view::hole_mm(&bb, bbo, h.hole) {
            painter.circle_stroke(pos(v.to_screen(mm), min), rr, ring);
            tip = Some(view::hole_label(h.hole));
        }
    }
    if let Some(t) = tip {
        resp.on_hover_text_at_pointer(t);
    }
}

fn header_name(board: &Board, i: usize) -> String {
    board
        .layout
        .as_ref()
        .and_then(|l| l.headers.get(i))
        .map(|h| h.name.clone())
        .unwrap_or_default()
}

fn mm_rect(v: &View, min: Pos2, a: Mm, b: Mm) -> Rect {
    Rect::from_two_pos(pos(v.to_screen(a), min), pos(v.to_screen(b), min))
}

fn draw_board(
    p: &egui::Painter,
    v: &View,
    min: Pos2,
    clip: Rect,
    board: &Board,
    o: Mm,
    pal: &Palette,
) {
    let Some(l) = board.layout.as_ref() else {
        return;
    };
    let r = mm_rect(v, min, o, (o.0 + l.width_mm, o.1 + l.height_mm));
    if !r.intersects(clip) {
        return;
    }
    p.rect_filled(r, 3.0 * v.scale, pal.board);
    let pitch = v.pitch_px();
    let pins = view::board_pins(board, o);
    let half = pitch * 0.5;
    let center_y = o.1 + l.height_mm / 2.0;
    for hi in 0..l.headers.len() {
        let mine: Vec<&PinHit> = pins.iter().filter(|q| q.header == hi).collect();
        if mine.is_empty() {
            continue;
        }
        let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
        for q in &mine {
            x0 = x0.min(q.mm.0);
            y0 = y0.min(q.mm.1);
            x1 = x1.max(q.mm.0);
            y1 = y1.max(q.mm.1);
        }
        let m = PITCH_MM / 2.0;
        let hr = mm_rect(v, min, (x0 - m, y0 - m), (x1 + m, y1 + m));
        if !hr.intersects(clip) {
            continue;
        }
        p.rect_filled(hr, 0.0, pal.header);
        for q in mine {
            let c = pos(v.to_screen(q.mm), min);
            if !clip.expand(40.0).contains(c) {
                continue;
            }
            p.rect_filled(
                Rect::from_center_size(c, Vec2::splat(half * 0.8)),
                0.0,
                pal.pad,
            );
            if pitch >= 26.0 {
                let (anchor, off) = if q.mm.1 > center_y {
                    (Align2::CENTER_BOTTOM, -half * 1.1)
                } else {
                    (Align2::CENTER_TOP, half * 1.1)
                };
                let fs = (pitch * 0.32).clamp(8.0, 14.0);
                p.text(
                    Pos2::new(c.x, c.y + off),
                    anchor,
                    &q.name,
                    FontId::monospace(fs),
                    Color32::WHITE,
                );
            }
        }
    }
}

fn draw_breadboard(
    p: &egui::Painter,
    v: &View,
    min: Pos2,
    clip: Rect,
    bb: &Breadboard,
    o: Mm,
    pal: &Palette,
) {
    let pm = PITCH_MM;
    let (w, _) = bb.size_cells();
    let body = mm_rect(
        v,
        min,
        (o.0, o.1 - 0.5 * pm),
        (o.0 + w as f64 * pm, o.1 + 17.5 * pm),
    );
    if !body.intersects(clip) {
        return;
    }
    let round = 0.4 * pm as f32 * v.scale;
    p.rect_filled(body, round, pal.bb_body);
    p.rect_stroke(body, round, Stroke::new(1.0, pal.bb_edge));
    let x0 = o.0 + 0.3 * pm;
    let x1 = o.0 + (w as f64 - 0.3) * pm;
    // Centre gap and rail stripes.
    p.rect_filled(
        mm_rect(v, min, (x0, o.1 + 7.6 * pm), (x1, o.1 + 9.4 * pm)),
        0.0,
        pal.gap,
    );
    let sw = (0.25 * pm as f32 * v.scale).clamp(1.0, 4.0);
    for (y, c) in [
        (-0.3, pal.plus),
        (1.4, pal.minus),
        (15.6, pal.minus),
        (17.3, pal.plus),
    ] {
        let a = pos(v.to_screen((x0, o.1 + y * pm)), min);
        let b = pos(v.to_screen((x1, o.1 + y * pm)), min);
        p.line_segment([a, b], Stroke::new(sw, c));
    }

    let pitch = v.pitch_px();
    if pitch < 4.0 {
        // Far zoom: strips as bars instead of holes.
        for row in 1..=bb.rows {
            let x = o.0 + row as f64 * pm;
            for (a, b) in [(3.0, 7.0), (10.0, 14.0)] {
                let r = mm_rect(
                    v,
                    min,
                    (x - 0.35 * pm, o.1 + (a - 0.4) * pm),
                    (x + 0.35 * pm, o.1 + (b + 0.4) * pm),
                );
                if r.intersects(clip) {
                    p.rect_filled(r, 0.0, pal.hole);
                }
            }
        }
        for (side, pol) in rails() {
            let a = bb.hole_cell(Hole::rail(side, pol, 0));
            let b = bb.hole_cell(Hole::rail(side, pol, bb.rail_len.saturating_sub(1)));
            let (Some(a), Some(b)) = (a, b) else {
                continue;
            };
            let r = mm_rect(
                v,
                min,
                (
                    o.0 + (a.0 as f64 - 0.4) * pm,
                    o.1 + (a.1 as f64 - 0.35) * pm,
                ),
                (
                    o.0 + (b.0 as f64 + 0.4) * pm,
                    o.1 + (b.1 as f64 + 0.35) * pm,
                ),
            );
            if r.intersects(clip) {
                p.rect_filled(r, 0.0, pal.hole);
            }
        }
        return;
    }
    // Holes: one mesh, culled to the clip rect.
    let mut mesh = Mesh::default();
    let hs = (pitch * 0.34).max(1.5);
    let cull = clip.expand(hs);
    for h in bb.holes() {
        if let Some(mm) = view::hole_mm(bb, o, h) {
            let c = pos(v.to_screen(mm), min);
            if cull.contains(c) {
                mesh.add_colored_rect(Rect::from_center_size(c, Vec2::splat(hs)), pal.hole);
            }
        }
    }
    p.add(mesh);
    if pitch >= 14.0 {
        let f = FontId::proportional((pitch * 0.38).clamp(8.0, 13.0));
        for row in 1..=bb.rows {
            if row == 1 || row % 5 == 0 {
                let c = pos(v.to_screen((o.0 + row as f64 * pm, o.1 + 2.2 * pm)), min);
                if cull.contains(c) {
                    p.text(
                        c,
                        Align2::CENTER_CENTER,
                        row.to_string(),
                        f.clone(),
                        pal.hole,
                    );
                }
            }
        }
        for (i, ch) in ('a'..='j').enumerate() {
            let y = 3 + i as u32 + 2 * u32::from(i >= 5);
            let c = pos(v.to_screen((o.0 + 0.45 * pm, o.1 + y as f64 * pm)), min);
            if cull.contains(c) {
                p.text(
                    c,
                    Align2::CENTER_CENTER,
                    ch.to_string(),
                    f.clone(),
                    pal.hole,
                );
            }
        }
    }
}

fn rails() -> [(RailSide, Polarity); 4] {
    [
        (RailSide::Top, Polarity::Plus),
        (RailSide::Top, Polarity::Minus),
        (RailSide::Bottom, Polarity::Minus),
        (RailSide::Bottom, Polarity::Plus),
    ]
}

fn draw_wires(
    p: &egui::Painter,
    v: &View,
    min: Pos2,
    project: &Project,
    board: &Board,
    bb: &Breadboard,
    pal: &Palette,
) {
    const COLORS: [(u8, u8, u8); 6] = [
        (220, 60, 60),
        (60, 160, 70),
        (60, 110, 220),
        (230, 170, 30),
        (150, 80, 200),
        (30, 170, 180),
    ];
    let (bo, bbo) = (project.board_origin_mm(), project.breadboard_origin_mm());
    let w = (0.5 * v.scale).clamp(1.5, 6.0);
    for (i, wire) in project.wires.iter().enumerate() {
        let a = view::node_mm(&wire.a, board, bo, bb, bbo);
        let b = view::node_mm(&wire.b, board, bo, bb, bbo);
        if let (Some(a), Some(b)) = (a, b) {
            let (r, g, bl) = COLORS[i % COLORS.len()];
            let (pa, pb) = (pos(v.to_screen(a), min), pos(v.to_screen(b), min));
            p.line_segment([pa, pb], Stroke::new(w, Color32::from_rgb(r, g, bl)));
            p.circle_filled(pa, w, pal.text);
            p.circle_filled(pb, w, pal.text);
        }
    }
}
