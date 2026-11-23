//! Canvas panel: board, breadboard and wires to scale, with pan/zoom and hover. The drawing is a
//! thin layer over the tested geometry in `view.rs`.
use super::palette::{fmt_ohm, led_rgb, paint_part, Editor, Moving, PaletteDrag, Selection, Tool};
use super::UiCtx;
use crate::emulator::Snapshot;
use crate::placement::{self, Geom};
use crate::project::{PlacedPart, Project};
use crate::state::{board_toml, BOARDS};
use crate::view::{self, HoleId, Mm, PinHit, View};
use egui::{Align2, Color32, FontId, Mesh, PointerButton, Pos2, Rect, Sense, Stroke, Vec2};
use pinboard_core::board::Board;
use pinboard_core::circuit::breadboard::{Breadboard, Hole, Polarity, RailSide};
use pinboard_core::circuit::component::Behavior;
use pinboard_core::circuit::component_loader::ComponentLibrary;
use pinboard_core::circuit::grid::PITCH_MM;
use pinboard_core::circuit::netlist::Node;

/// Per-session canvas state (not saved).
#[derive(Debug, Clone, Default)]
pub struct CanvasState {
    pub view: View,
    /// Auto-fit bookkeeping (board change, resize, manual pan/zoom).
    pub autofit: view::AutoFit,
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
#[allow(dead_code)]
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
    st.editor.ensure_library(cx.data_dir);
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
        st.editor.history.clear();
        st.editor.selection = Selection::None;
        st.editor.wire_start = None;
    }
    let project = &mut st.project;
    let ed = &mut st.editor;
    let lib = ed.library.take().unwrap_or_default();
    let label = BOARDS.iter().find(|b| b.0 == want).map_or(&*want, |b| b.1);

    ui.horizontal(|ui| {
        let fit = ui
            .button("Fit")
            .on_hover_text("Fit board and breadboard in view");
        if ui
            .selectable_label(ed.tool == Tool::Wire, "Wire (W)")
            .clicked()
        {
            ed.tool = if ed.tool == Tool::Wire {
                Tool::Select
            } else {
                Tool::Wire
            };
            ed.wire_start = None;
            ed.armed = None;
        }
        if ui.button("Undo").clicked() && ed.history.undo(project) {
            after_history_step(ed);
        }
        if ui.button("Redo").clicked() && ed.history.redo(project) {
            after_history_step(ed);
        }
        if ui.button("Check").clicked() {
            ed.warnings = project.validate(&lib, board);
            if ed.warnings.is_empty() {
                ed.message = Some("Circuit check: no problems".into());
            }
        }
        ui.label(format!("{label}  |  {:.1} px/mm", canvas.view.scale));
        if let Some(m) = &ed.message {
            ui.colored_label(ui.visuals().warn_fg_color, m);
        }
        if fit.clicked() {
            canvas.autofit.reset();
        }
    });
    for w in &ed.warnings {
        ui.colored_label(ui.visuals().warn_fg_color, w);
    }

    let (resp, painter) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
    let rect = resp.rect;
    let min = rect.min;
    let size = (rect.width(), rect.height());
    if canvas.autofit.needs_fit(&want, size) {
        canvas
            .view
            .fit(project.bounds_mm(Some(board)), size, view::fit_margin(size));
        canvas.autofit.mark_fitted(&want, size);
    }

    // Input: pan and zoom.
    let space = ui.input(|i| i.key_down(egui::Key::Space));
    if resp.dragged_by(PointerButton::Secondary)
        || resp.dragged_by(PointerButton::Middle)
        || (space && resp.dragged_by(PointerButton::Primary))
    {
        let d = resp.drag_delta();
        canvas.view.pan(d.x, d.y);
        canvas.autofit.mark_moved();
    }
    if let Some(p) = resp.hover_pos() {
        let (scroll, pinch) = ui.input(|i| (i.smooth_scroll_delta.y, i.zoom_delta()));
        let f = (scroll * 0.0025).exp() * pinch;
        if f != 1.0 {
            canvas.view.zoom_at(f, (p.x - min.x, p.y - min.y));
            canvas.autofit.mark_moved();
        }
    }

    let pal = Palette::new(ui.visuals().dark_mode, want.contains("mega"));
    let painter = painter.with_clip_rect(rect);
    painter.rect_filled(rect, 0.0, pal.bg);
    let v = canvas.view;
    let bb = project.primary_breadboard();
    let (bo, bbo) = (project.board_origin_mm(), project.breadboard_origin_mm());
    draw_board(&painter, &v, min, rect, board, bo, &pal, cx.snap);
    draw_breadboard(&painter, &v, min, rect, &bb, bbo, &pal);

    let ctx = ui.ctx().clone();
    let ptr = ctx.pointer_hover_pos().filter(|p| rect.contains(*p));
    let local = ptr.map(|p| (p.x - min.x, p.y - min.y));
    let pitch = v.pitch_px();
    let r = (pitch * 0.5).clamp(4.0, 14.0);

    // Hover: pins win over holes.
    canvas.hover_hole = None;
    canvas.hover_pin = None;
    if let Some(l) = local {
        canvas.hover_pin = view::nearest_header_pin(&v, board, bo, l, r);
        if canvas.hover_pin.is_none() && pitch >= 5.0 {
            canvas.hover_hole = view::nearest_hole(&v, &bb, 0, bbo, l, r);
        }
    }

    // Keyboard.
    if !ctx.wants_keyboard_input() {
        keys(&ctx, ed, project, &lib, &bb);
    }

    // What is being placed: a palette drag or an armed component.
    let drag = egui::DragAndDrop::payload::<PaletteDrag>(&ctx).map(|p| p.0.clone());
    let placing = drag.clone().or_else(|| ed.armed.clone());
    let released = ctx.input(|i| i.pointer.any_released());
    let clicked = resp.clicked_by(PointerButton::Primary) && !space;
    if let (Some(name), Some(l)) = (placing.as_deref(), local) {
        if let Some(def) = lib.get(name) {
            let rot = ed.armed_rotation;
            let anchor = view::nearest_hole(&v, &bb, 0, bbo, l, pitch * 1.6);
            let occ = placement::occupancy(&bb, &project.components, &lib);
            let chk = anchor.map(|a| placement::check(&bb, def, a.hole, rot, &occ, None));
            if let (Some(a), Some(c)) = (anchor, &chk) {
                if let Some(p0) = view::hole_mm(&bb, bbo, a.hole) {
                    let g = Geom::of(def, rot);
                    let map = |q: (f64, f64)| pos(v.to_screen((p0.0 + q.0, p0.1 + q.1)), min);
                    let tint = if c.ok() {
                        Color32::from_rgb(80, 200, 100)
                    } else {
                        Color32::from_rgb(230, 70, 70)
                    };
                    paint_part(
                        &painter,
                        def,
                        &g,
                        &map,
                        v.scale,
                        Some(tint),
                        None,
                        None,
                        false,
                    );
                }
            }
            if (drag.is_some() && released) || (drag.is_none() && clicked) {
                match (anchor, chk) {
                    (Some(a), Some(c)) if c.ok() => {
                        ed.history.record(project);
                        let id = project.unique_id(name);
                        project.add_part(PlacedPart::new(&id, name, a.hole, rot));
                        ed.selection = Selection::Part(id);
                        ed.message = c.warnings.first().cloned();
                    }
                    (_, Some(c)) => ed.message = c.error.map(|e| e.to_string()),
                    _ => ed.message = Some("drop on a breadboard hole".into()),
                }
            }
        }
    }
    if drag.is_some() && released {
        egui::DragAndDrop::clear_payload(&ctx);
    }

    // Select tool: select, move, press buttons.
    if placing.is_none() && ed.tool == Tool::Select && !space {
        if let Some(l) = local {
            let mm = v.to_mm(l);
            let hit = part_at(project, &lib, &bb, bbo, mm);
            if resp.drag_started_by(PointerButton::Primary)
                || ctx.input(|i| i.pointer.primary_pressed())
            {
                if let Some(id) = &hit {
                    ed.selection = Selection::Part(id.clone());
                    let p0 = project
                        .part(id)
                        .and_then(|p| view::hole_mm(&bb, bbo, p.origin.1))
                        .unwrap_or(mm);
                    if resp.drag_started_by(PointerButton::Primary) {
                        ed.moving = Some(Moving {
                            id: id.clone(),
                            grab_mm: (mm.0 - p0.0, mm.1 - p0.1),
                            recorded: false,
                        });
                    }
                    let is_button = project
                        .part(id)
                        .and_then(|p| lib.get(&p.component))
                        .is_some_and(|d| matches!(d.behavior, Behavior::Pushbutton { .. }));
                    if is_button && cx.snap.running {
                        ed.pressed = Some(id.clone());
                    }
                }
            }
            if let Some(m) = ed.moving.clone() {
                if resp.dragged_by(PointerButton::Primary) {
                    let q = v.to_screen((mm.0 - m.grab_mm.0, mm.1 - m.grab_mm.1));
                    let anchor = view::nearest_hole(&v, &bb, 0, bbo, q, pitch * 1.2);
                    let cur = project.part(&m.id).cloned();
                    if let (Some(a), Some(cur), Some(def)) = (
                        anchor,
                        cur.as_ref(),
                        cur.as_ref().and_then(|c| lib.get(&c.component)),
                    ) {
                        if a.hole != cur.origin.1 {
                            let occ = placement::occupancy(&bb, &project.components, &lib);
                            let c =
                                placement::check(&bb, def, a.hole, cur.rotation, &occ, Some(&m.id));
                            if c.ok() {
                                if !m.recorded {
                                    ed.history.record(project);
                                    if let Some(mm2) = ed.moving.as_mut() {
                                        mm2.recorded = true;
                                    }
                                }
                                if let Some(p) = project.part_mut(&m.id) {
                                    p.origin.1 = a.hole;
                                }
                                ed.message = c.warnings.first().cloned();
                            }
                        }
                    }
                }
            }
            if clicked && hit.is_none() {
                let bestw = project
                    .wires
                    .iter()
                    .enumerate()
                    .filter_map(|(i, w)| {
                        let a = view::node_mm(&w.a, board, bo, &bb, bbo)?;
                        let b = view::node_mm(&w.b, board, bo, &bb, bbo)?;
                        let d = placement::dist_to_segment(mm, a, b);
                        (d < PITCH_MM * 0.4).then_some((d, i))
                    })
                    .min_by(|a, b| a.0.total_cmp(&b.0));
                ed.selection = bestw.map_or(Selection::None, |(_, i)| Selection::Wire(i));
            }
        }
    }
    if resp.drag_stopped() || ctx.input(|i| i.pointer.any_released()) {
        ed.moving = None;
        ed.pressed = None;
    }
    // Pointer left the canvas while holding a button: release it.
    if local.is_none() {
        ed.pressed = None;
    }
    // Window lost focus (alt-tab, minimize): no mouse-up will arrive, so release.
    if !ctx.input(|i| i.focused) {
        ed.pressed = None;
    }

    // Wire tool.
    if ed.tool == Tool::Wire && !space {
        if let Some(l) = local {
            let node = canvas
                .hover_pin
                .as_ref()
                .map(|p| Node::BoardPin(p.name.clone()))
                .or_else(|| {
                    canvas.hover_hole.map(|h| Node::Hole {
                        breadboard: h.breadboard,
                        hole: h.hole,
                    })
                });
            if clicked {
                match (ed.wire_start.clone(), node.clone()) {
                    (None, Some(n)) => ed.wire_start = Some(n),
                    (Some(a), Some(b)) => match project.check_wire(&a, &b) {
                        Ok(()) => {
                            ed.history.record(project);
                            let _ = project.add_wire(a, b);
                            ed.wire_start = None;
                            ed.message = None;
                        }
                        Err(e) => ed.message = Some(e.to_string()),
                    },
                    _ => {}
                }
            }
            if let Some(a) = &ed.wire_start {
                if let Some(am) = view::node_mm(a, board, bo, &bb, bbo) {
                    let end = node
                        .as_ref()
                        .and_then(|n| view::node_mm(n, board, bo, &bb, bbo))
                        .map_or(pos(l, min), |m| pos(v.to_screen(m), min));
                    painter.line_segment(
                        [pos(v.to_screen(am), min), end],
                        Stroke::new(2.0, pal.hover),
                    );
                }
            }
        }
    }

    draw_parts(
        &painter, &v, min, project, &lib, &bb, bbo, ed, &pal, cx.snap,
    );
    let sel_wire = match ed.selection {
        Selection::Wire(i) => Some(i),
        _ => None,
    };
    draw_wires(&painter, &v, min, project, board, &bb, &pal, sel_wire);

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
    ed.library = Some(lib);
}

/// After undo or redo, `Selection::Wire(i)` and `Part(id)` may point at other contents:
/// drop the selection so Delete cannot remove the wrong item.
fn after_history_step(ed: &mut Editor) {
    ed.selection = Selection::None;
}

/// Keyboard shortcuts: W, Esc, R, Delete/Backspace, undo/redo.
fn keys(
    ctx: &egui::Context,
    ed: &mut Editor,
    project: &mut Project,
    lib: &ComponentLibrary,
    bb: &Breadboard,
) {
    use egui::{Key, Modifiers};
    let (redo, undo, redo_y) = ctx.input_mut(|i| {
        (
            i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z),
            i.consume_key(Modifiers::COMMAND, Key::Z),
            i.consume_key(Modifiers::COMMAND, Key::Y),
        )
    });
    if redo || redo_y {
        if ed.history.redo(project) {
            after_history_step(ed);
        }
    } else if undo && ed.history.undo(project) {
        after_history_step(ed);
    }
    let (w, esc, rot, del) = ctx.input(|i| {
        (
            i.key_pressed(Key::W),
            i.key_pressed(Key::Escape),
            i.key_pressed(Key::R),
            i.key_pressed(Key::Delete) || i.key_pressed(Key::Backspace),
        )
    });
    if w {
        ed.tool = if ed.tool == Tool::Wire {
            Tool::Select
        } else {
            Tool::Wire
        };
        ed.wire_start = None;
        ed.armed = None;
    }
    if esc {
        egui::DragAndDrop::clear_payload(ctx);
        if let Some(m) = ed.moving.take() {
            // Cancel a part move: restore the position recorded at its start.
            if m.recorded && ed.history.undo(project) {
                after_history_step(ed);
            }
        } else if ed.wire_start.is_some() {
            ed.wire_start = None;
        } else if ed.armed.is_some() {
            ed.armed = None;
        } else if ed.tool == Tool::Wire {
            ed.tool = Tool::Select;
        } else {
            ed.selection = Selection::None;
        }
    }
    if rot {
        if ed.armed.is_some() {
            ed.armed_rotation = ed.armed_rotation.cw();
        } else if let Selection::Part(id) = ed.selection.clone() {
            if let Some(cur) = project.part(&id).cloned() {
                let next = cur.rotation.cw();
                if let Some(def) = lib.get(&cur.component) {
                    let occ = placement::occupancy(bb, &project.components, lib);
                    let c = placement::check(bb, def, cur.origin.1, next, &occ, Some(&id));
                    if c.ok() {
                        ed.history.record(project);
                        if let Some(p) = project.part_mut(&id) {
                            p.rotation = next;
                        }
                    } else {
                        ed.message = c.error.map(|e| e.to_string());
                    }
                }
            }
        }
    }
    if del {
        match ed.selection.clone() {
            Selection::Part(id) => {
                ed.history.record(project);
                project.remove_part(&id);
            }
            Selection::Wire(i) => {
                ed.history.record(project);
                project.remove_wire(i);
            }
            Selection::None => {}
        }
        ed.selection = Selection::None;
    }
}

fn part_at(
    project: &Project,
    lib: &ComponentLibrary,
    bb: &Breadboard,
    bbo: Mm,
    mm: Mm,
) -> Option<String> {
    project
        .components
        .iter()
        .rev()
        .find(|p| {
            let (Some(def), Some(p0)) = (lib.get(&p.component), view::hole_mm(bb, bbo, p.origin.1))
            else {
                return false;
            };
            Geom::of(def, p.rotation).contains((mm.0 - p0.0, mm.1 - p0.1))
        })
        .map(|p| p.id.clone())
}

#[allow(clippy::too_many_arguments)]
fn draw_parts(
    painter: &egui::Painter,
    v: &View,
    min: Pos2,
    project: &Project,
    lib: &ComponentLibrary,
    bb: &Breadboard,
    bbo: Mm,
    ed: &Editor,
    pal: &Palette,
    snap: &Snapshot,
) {
    for p in &project.components {
        let (Some(def), Some(p0)) = (lib.get(&p.component), view::hole_mm(bb, bbo, p.origin.1))
        else {
            continue;
        };
        let g = Geom::of(def, p.rotation);
        let map = |q: (f64, f64)| pos(v.to_screen((p0.0 + q.0, p0.1 + q.1)), min);
        let label = p.resistance_ohm.or(match def.behavior {
            Behavior::Resistor { resistance_ohm } => Some(resistance_ohm),
            _ => None,
        });
        let label = label.map(fmt_ohm);
        let pressed = ed.pressed.as_deref() == Some(p.id.as_str());
        paint_part(
            painter,
            def,
            &g,
            &map,
            v.scale,
            None,
            p.color,
            label.as_deref(),
            pressed,
        );
        if let Behavior::Led { color, .. } = &def.behavior {
            let b = snap
                .leds
                .iter()
                .find(|l| l.id == p.id)
                .map_or(0.0, |l| l.brightness);
            if b > 0.02 {
                let col = led_rgb(p.color.unwrap_or(*color));
                let r = Rect::from_two_pos(
                    map((g.center.0 - g.half.0, g.center.1 - g.half.1)),
                    map((g.center.0 + g.half.0, g.center.1 + g.half.1)),
                );
                let (c, rad) = (map(g.center), r.width().min(r.height()) / 2.0);
                let b = b.min(1.0);
                painter.circle_filled(c, rad * (1.0 + 1.6 * b), col.gamma_multiply(0.35 * b));
                painter.circle_filled(c, rad, col.gamma_multiply(b.max(0.3)));
                painter.circle_filled(c, rad * 0.4, Color32::WHITE.gamma_multiply(0.6 * b));
                painter.circle_stroke(c, rad, Stroke::new(1.0, Color32::from_gray(40)));
            }
        }
        if ed.selection == Selection::Part(p.id.clone()) {
            let r = Rect::from_two_pos(
                map((g.center.0 - g.half.0, g.center.1 - g.half.1)),
                map((g.center.0 + g.half.0, g.center.1 + g.half.1)),
            )
            .expand(3.0);
            painter.rect_stroke(r, 3.0, Stroke::new(2.0, pal.hover));
        }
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

#[allow(clippy::too_many_arguments)]
fn draw_board(
    p: &egui::Painter,
    v: &View,
    min: Pos2,
    clip: Rect,
    board: &Board,
    o: Mm,
    pal: &Palette,
    snap: &Snapshot,
) {
    let Some(l) = board.layout.as_ref() else {
        return;
    };
    let r = mm_rect(v, min, o, (o.0 + l.width_mm, o.1 + l.height_mm));
    if !r.intersects(clip) {
        return;
    }
    if !super::board_art::draw(p, v, min, clip, board, o, pal.bg) {
        p.rect_filled(r, 3.0 * v.scale, pal.board);
    }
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
            if pitch >= 14.0 {
                let st = board
                    .pins
                    .iter()
                    .find(|b| b.name == q.name)
                    .and_then(|b| snap.pins.get(b.digital as usize));
                let over = snap.circuit_warnings.contains(&q.name);
                if let Some(st) = st {
                    pin_dot(p, c, half * 0.3, st, over);
                }
            }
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

/// Level dot: filled = driven output (bright high / dim low), ring = input.
/// `over`: pin named in an overcurrent warning, drawn red and larger.
fn pin_dot(p: &egui::Painter, c: Pos2, r: f32, st: &crate::emulator::PinState, over: bool) {
    let (hi, lo) = (
        Color32::from_rgb(90, 255, 90),
        Color32::from_rgb(25, 80, 25),
    );
    let (col, r) = if over {
        (Color32::from_rgb(255, 40, 40), r * 1.4)
    } else if st.level {
        (hi, r)
    } else {
        (lo, r)
    };
    if st.driven.is_some() {
        p.circle_filled(c, r, col);
    } else {
        p.circle_stroke(c, r, Stroke::new(1.5, col));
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

#[allow(clippy::too_many_arguments)]
fn draw_wires(
    p: &egui::Painter,
    v: &View,
    min: Pos2,
    project: &Project,
    board: &Board,
    bb: &Breadboard,
    pal: &Palette,
    selected: Option<usize>,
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
            let w = if selected == Some(i) { w * 2.0 } else { w };
            p.line_segment([pa, pb], Stroke::new(w, Color32::from_rgb(r, g, bl)));
            p.circle_filled(pa, w, pal.text);
            p.circle_filled(pb, w, pal.text);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn history_step_drops_selection() {
        let mut ed = Editor::default();
        let mut p = Project::default();
        ed.history.record(&p);
        p.add_wire(Node::BoardPin("D2".into()), Node::BoardPin("D3".into()))
            .unwrap();
        ed.selection = Selection::Wire(0);
        assert!(ed.history.undo(&mut p));
        after_history_step(&mut ed);
        assert_eq!(ed.selection, Selection::None);
        ed.selection = Selection::Wire(0);
        assert!(ed.history.redo(&mut p));
        after_history_step(&mut ed);
        assert_eq!(ed.selection, Selection::None);
    }
}
