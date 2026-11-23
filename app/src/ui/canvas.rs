//! Canvas panel: board, breadboards, parts and wires to scale, with pan/zoom and hover. The
//! drawing is a thin layer over the tested geometry in `view.rs`, `placement.rs` and
//! `project.rs`; the sub-modules hold the breadboard, part, wire and board code.
mod board;
mod breadboards;
mod parts;
mod wires;

use super::palette::{BreadboardDrag, Editor, PaletteDrag, Selection, Tool};
use super::UiCtx;
use crate::project::Project;
use crate::state::{board_toml, BOARDS};
use crate::view::{self, Endpoint, Mm, Pt, View};
use egui::{Color32, FontId, PointerButton, Pos2, Rect, Sense, Vec2};
use pinboard_core::board::Board;
use pinboard_core::circuit::component_loader::ComponentLibrary;
use pinboard_core::circuit::netlist::Node;

/// Per-session canvas state (not saved).
#[derive(Debug, Clone, Default)]
pub struct CanvasState {
    pub view: View,
    /// Auto-fit bookkeeping (board change, resize, manual pan/zoom).
    pub autofit: view::AutoFit,
    board: Option<(String, Result<Board, String>)>,
    /// Header pin or breadboard hole under the pointer (what the wire tool would pick).
    pub hover: Option<Endpoint>,
    /// Pointer position in mm at the last primary press (grab offset of a drag).
    press_mm: Option<Mm>,
    /// Net label of the hovered endpoint: (project revision, node, label).
    net_cache: Option<(u64, Node, Option<String>)>,
}

pub(super) struct Palette {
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
                (true, false) => rgb(0, 118, 128),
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

/// Everything the drawing helpers need for one frame.
pub(super) struct Frame<'a> {
    pub p: &'a egui::Painter,
    pub v: View,
    /// Top-left of the canvas rect (view points are relative to it).
    pub min: Pos2,
    pub rect: Rect,
    pub pal: &'a Palette,
}

impl Frame<'_> {
    pub fn pos(&self, mm: Mm) -> Pos2 {
        pos(self.v.to_screen(mm), self.min)
    }

    /// A small label box next to `at`; red when `bad`.
    pub fn tip(&self, at: Pos2, text: &str, bad: bool) {
        if text.is_empty() {
            return;
        }
        let g = self
            .p
            .layout_no_wrap(text.to_string(), FontId::proportional(13.0), Color32::WHITE);
        let size = g.size() + Vec2::new(12.0, 8.0);
        let mut tl = at + Vec2::new(14.0, 16.0);
        if tl.x + size.x > self.rect.right() {
            tl.x = (at.x - 14.0 - size.x).max(self.rect.left());
        }
        if tl.y + size.y > self.rect.bottom() {
            tl.y = (at.y - 16.0 - size.y).max(self.rect.top());
        }
        let r = Rect::from_min_size(tl, size);
        let bg = if bad {
            Color32::from_rgb(150, 40, 40)
        } else {
            Color32::from_rgb(30, 32, 36)
        };
        self.p.rect_filled(r, 4.0, bg.gamma_multiply(0.95));
        self.p
            .galley(r.min + Vec2::new(6.0, 4.0), g, Color32::WHITE);
    }
}

pub(super) fn pos(p: view::Pt, min: Pos2) -> Pos2 {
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

/// What a press on empty-tool canvas lands on: parts, then wires, then breadboards.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Pick {
    Part(String),
    Wire(usize),
    Breadboard(usize),
    Nothing,
}

pub(super) fn pick(
    project: &Project,
    lib: &ComponentLibrary,
    board: &Board,
    mm: Mm,
    v: &View,
) -> Pick {
    if let Some(id) = parts::part_at(project, lib, mm) {
        return Pick::Part(id);
    }
    // 6 px of slack, at least 0.4 pitch.
    if let Some(i) = wires::wire_at(project, board, mm, 6.0 / v.scale as f64) {
        return Pick::Wire(i);
    }
    project
        .breadboard_at_mm(mm)
        .map_or(Pick::Nothing, |id| Pick::Breadboard(id.index()))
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
        let fit = ui.button("Fit").on_hover_text("Fit everything in view");
        if ui
            .selectable_label(ed.tool == Tool::Wire, "Wire (W)")
            .on_hover_text("Click a header pin or breadboard hole, then another")
            .clicked()
        {
            toggle_wire(ed);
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
    let fr = Frame {
        p: &painter,
        v,
        min,
        rect,
        pal: &pal,
    };
    board::draw_board(
        &painter,
        &v,
        min,
        rect,
        board,
        project.board_origin_mm(),
        &pal,
        cx.snap,
    );
    for spec in &project.breadboards {
        let sel = ed.selection == Selection::Breadboard(spec.id.index());
        breadboards::draw(&fr, spec, sel, None);
    }

    let ctx = ui.ctx().clone();
    let ptr = ctx.pointer_hover_pos().filter(|p| rect.contains(*p));
    let local: Option<Pt> = ptr.map(|p| (p.x - min.x, p.y - min.y));
    let mm = local.map(|l| v.to_mm(l));

    // Keyboard.
    if !ctx.wants_keyboard_input() {
        keys(&ctx, ed, project, &lib, board);
    }

    // What is being placed: a palette drag or an armed item.
    let drag = egui::DragAndDrop::payload::<PaletteDrag>(&ctx).map(|p| p.0.clone());
    let drag_bb = egui::DragAndDrop::payload::<BreadboardDrag>(&ctx).map(|p| p.0.clone());
    let placing = drag.clone().or_else(|| ed.armed.clone());
    let placing_bb = drag_bb.clone().or_else(|| ed.armed_breadboard.clone());
    let released = ctx.input(|i| i.pointer.any_released());
    let clicked = resp.clicked_by(PointerButton::Primary) && !space;
    let mut tips: Vec<(Pos2, String, bool)> = Vec::new();

    if let (Some(name), Some(l), Some(m)) = (placing.as_deref(), local, mm) {
        if let Some(def) = lib.get(name) {
            let rot = ed.armed_rotation;
            let g = parts::ghost(project, &lib, def, rot, m, parts::DROP_REACH_MM, None);
            let here = pos(l, min);
            match &g {
                Some(g) => {
                    if let Some(why) = parts::paint_ghost(&fr, def, g) {
                        tips.push((here, why, true));
                    }
                }
                None => tips.push((here, "drop on a breadboard hole".into(), true)),
            }
            if (drag.is_some() && released) || (drag.is_none() && clicked) {
                match g {
                    Some(g) if g.check.ok() => parts::commit(project, ed, name, rot, &g),
                    Some(g) => ed.message = g.check.error.as_ref().map(parts::reason),
                    None => ed.message = Some("drop on a breadboard hole".into()),
                }
            }
        }
    }
    if let (Some(preset), Some(m), Some(l)) = (placing_bb.as_ref(), mm, local) {
        if let Some(g) = breadboards::ghost(project, board, preset, ed.armed_bb_rotation, m) {
            let ok = g.err.is_none();
            let tint = if ok {
                Color32::from_rgb(80, 200, 100)
            } else {
                Color32::from_rgb(230, 70, 70)
            };
            breadboards::draw(&fr, &g.spec, false, Some(tint));
            if let Some(e) = &g.err {
                tips.push((pos(l, min), e.clone(), true));
            }
            if (drag_bb.is_some() && released) || (drag_bb.is_none() && clicked) {
                breadboards::commit(project, ed, board, &g);
            }
        }
    }
    if (drag.is_some() || drag_bb.is_some()) && released {
        egui::DragAndDrop::clear_payload(&ctx);
    }
    let placing_any = placing.is_some() || placing_bb.is_some();

    // Select tool: select, move parts and breadboards, press buttons.
    if !placing_any && ed.tool == Tool::Select && !space {
        if let (Some(_), Some(m)) = (local, mm) {
            let pressed = ctx.input(|i| i.pointer.primary_pressed()) && resp.hovered();
            if pressed {
                canvas.press_mm = Some(m);
                let hit = pick(project, &lib, board, m, &v);
                ed.selection = match &hit {
                    Pick::Part(id) => Selection::Part(id.clone()),
                    Pick::Wire(i) => Selection::Wire(*i),
                    Pick::Breadboard(id) => Selection::Breadboard(*id),
                    Pick::Nothing => Selection::None,
                };
                if let Pick::Part(id) = &hit {
                    let is_button = project
                        .part(id)
                        .and_then(|p| lib.get(&p.component))
                        .is_some_and(|d| {
                            matches!(
                                d.behavior,
                                pinboard_core::circuit::component::Behavior::Pushbutton { .. }
                            )
                        });
                    if is_button && cx.snap.running {
                        ed.pressed = Some(id.clone());
                    }
                }
            }
            if resp.drag_started_by(PointerButton::Primary) {
                let press = canvas.press_mm.unwrap_or(m);
                match ed.selection.clone() {
                    Selection::Part(id) => {
                        let p0 = parts::part_origin_mm(project, &id).unwrap_or(press);
                        ed.moving = Some(super::palette::Moving {
                            id,
                            grab_mm: (press.0 - p0.0, press.1 - p0.1),
                            recorded: false,
                        });
                    }
                    Selection::Breadboard(id) => breadboards::start_move(ed, project, id, press),
                    _ => {}
                }
            }
            if resp.dragged_by(PointerButton::Primary) {
                if let Some(mv) = ed.moving.clone() {
                    parts::drag_move(project, &lib, ed, &mv, m);
                }
                if ed.moving_bb.is_some() {
                    breadboards::drag_move(project, ed, board, m);
                }
            }
        }
    }
    if resp.drag_stopped() || ctx.input(|i| i.pointer.any_released()) {
        ed.moving = None;
        ed.moving_bb = None;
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

    // Hover: header pins first, then holes of any breadboard.
    canvas.hover = None;
    if !placing_any && ed.moving.is_none() && ed.moving_bb.is_none() && !space {
        if let Some(l) = local.filter(|_| resp.hovered()) {
            canvas.hover = view::resolve_wire_endpoint(&v, board, project, l);
        }
    }

    // Wire tool.
    if ed.tool == Tool::Wire && !space && clicked {
        wires::click(project, ed, canvas.hover.as_ref());
    }

    parts::draw(&fr, project, &lib, ed, cx.snap);
    let sel_wire = match ed.selection {
        Selection::Wire(i) => Some(i),
        _ => None,
    };
    wires::draw(&fr, project, board, sel_wire);
    if let (Some(a), Some(p)) = (&ed.wire_start, ptr) {
        if ed.tool == Tool::Wire {
            wires::preview(&fr, project, board, a, canvas.hover.as_ref(), p);
        }
    }

    // Hover ring and tooltip (pins and holes).
    if let (Some(h), Some(p)) = (canvas.hover.as_ref(), ptr) {
        let rr = if h.pin.is_some() {
            (v.pitch_px() * 0.5).max(6.0)
        } else {
            (v.pitch_px() * 0.45).max(4.0)
        };
        painter.circle_stroke(fr.pos(h.mm), rr, egui::Stroke::new(2.0, pal.hover));
        let rev = project.revision();
        if canvas
            .net_cache
            .as_ref()
            .is_none_or(|c| c.0 != rev || c.1 != h.node)
        {
            let n = wires::net_label(project, &lib, board, &h.node);
            canvas.net_cache = Some((rev, h.node.clone(), n));
        }
        let net = canvas.net_cache.as_ref().and_then(|c| c.2.as_deref());
        tips.push((p, wires::tip_text(project, board, h, net), false));
    }
    if ed.tool == Tool::Wire && ed.wire_start.is_some() {
        if let Some(p) = ptr {
            if canvas.hover.is_none() {
                tips.push((
                    p,
                    "end the wire on a pin or hole (Esc cancels)".into(),
                    false,
                ));
            }
        }
    }
    for (at, text, bad) in tips {
        fr.tip(at, &text, bad);
    }
    ed.library = Some(lib);
}

fn toggle_wire(ed: &mut Editor) {
    ed.tool = if ed.tool == Tool::Wire {
        Tool::Select
    } else {
        Tool::Wire
    };
    ed.wire_start = None;
    ed.armed = None;
    ed.armed_breadboard = None;
}

/// After undo or redo, `Selection::Wire(i)`, `Part(id)` and `Breadboard(id)` may point at other
/// contents: drop the selection so Delete cannot remove the wrong item.
fn after_history_step(ed: &mut Editor) {
    ed.selection = Selection::None;
}

/// Keyboard shortcuts: W, Esc, R, Delete/Backspace, undo/redo.
fn keys(
    ctx: &egui::Context,
    ed: &mut Editor,
    project: &mut Project,
    lib: &ComponentLibrary,
    board: &Board,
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
        toggle_wire(ed);
    }
    if esc {
        egui::DragAndDrop::clear_payload(ctx);
        if let Some(m) = ed.moving.take() {
            // Cancel a part move: restore the position recorded at its start.
            if m.recorded && ed.history.undo(project) {
                after_history_step(ed);
            }
        } else if let Some(m) = ed.moving_bb.take() {
            if m.recorded && ed.history.undo(project) {
                after_history_step(ed);
            }
        } else if ed.wire_start.is_some() {
            ed.wire_start = None;
        } else if ed.armed.is_some() || ed.armed_breadboard.is_some() {
            ed.armed = None;
            ed.armed_breadboard = None;
        } else if ed.tool == Tool::Wire {
            ed.tool = Tool::Select;
        } else {
            ed.selection = Selection::None;
        }
    }
    if rot {
        let drag_bb = egui::DragAndDrop::has_payload_of_type::<BreadboardDrag>(ctx);
        let drag_part = egui::DragAndDrop::has_payload_of_type::<PaletteDrag>(ctx);
        if ed.armed_breadboard.is_some() || drag_bb {
            ed.armed_bb_rotation = (ed.armed_bb_rotation + 1) % 4;
        } else if ed.armed.is_some() || drag_part {
            ed.armed_rotation = ed.armed_rotation.cw();
        } else {
            match ed.selection.clone() {
                Selection::Part(id) => parts::rotate(project, lib, ed, &id),
                Selection::Breadboard(id) => breadboards::rotate(project, ed, board, id),
                _ => {}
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
            Selection::Breadboard(id) => breadboards::delete(project, ed, id),
            Selection::None => {}
        }
        ed.selection = Selection::None;
    }
}

#[cfg(test)]
mod tests;
