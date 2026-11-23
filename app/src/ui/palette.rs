//! Component palette (left panel), editor state shared with the canvas, the properties of the
//! selected part and the project file dialog. Placement rules live in `placement.rs`.
use super::UiCtx;
use crate::placement::Geom;
use crate::project::{History, Project, Rotation, WIRE_COLORS};
use crate::state::AppState;
use egui::{Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, Vec2};
use pinboard_core::circuit::breadboard::BreadboardPreset;
use pinboard_core::circuit::component::{Behavior, Component, LedColor};
use pinboard_core::circuit::component_loader::ComponentLibrary;
use pinboard_core::circuit::netlist::Node;
use std::collections::BTreeMap;
use std::path::Path;

/// Payload of a palette drag: the component name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaletteDrag(pub String);

/// Payload of a palette drag of a breadboard preset.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BreadboardDrag(pub BreadboardPreset);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tool {
    #[default]
    Select,
    Wire,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Selection {
    #[default]
    None,
    Part(String),
    Wire(usize),
    /// Breadboard id (`Node::Hole::breadboard`).
    Breadboard(usize),
}

#[derive(Debug, Clone)]
pub struct FileDialog {
    pub save: bool,
    pub path: String,
    pub error: Option<String>,
}

/// A placed part being dragged with the pointer.
#[derive(Debug, Clone)]
pub struct Moving {
    pub id: String,
    /// Pointer minus pin 0, in mm, at the press.
    pub grab_mm: (f64, f64),
    pub recorded: bool,
}

/// A placed breadboard being dragged with the pointer.
#[derive(Debug, Clone)]
pub struct MovingBb {
    pub id: usize,
    /// Pointer minus the breadboard origin, in mm, at the press.
    pub grab_mm: (f64, f64),
    pub recorded: bool,
}

/// Editing state (not saved).
#[derive(Debug, Clone, Default)]
pub struct Editor {
    pub library: Option<ComponentLibrary>,
    pub lib_errors: Vec<String>,
    pub tool: Tool,
    pub selection: Selection,
    /// Component armed by a palette click, placed by the next canvas click.
    pub armed: Option<String>,
    pub armed_rotation: Rotation,
    /// Breadboard preset armed by a palette click, placed by the next canvas click.
    pub armed_breadboard: Option<BreadboardPreset>,
    /// Clockwise quarter turns of the breadboard being placed.
    pub armed_bb_rotation: u8,
    pub moving_bb: Option<MovingBb>,
    pub search: String,
    pub history: History,
    pub wire_start: Option<Node>,
    pub moving: Option<Moving>,
    /// Pushbutton held with the mouse while running (the emulator wiring reads this).
    pub pressed: Option<String>,
    /// Last placement or wire problem, shown above the canvas.
    pub message: Option<String>,
    pub dialog: Option<FileDialog>,
    /// Result of the last "Check" (Project::validate).
    pub warnings: Vec<String>,
}

impl Editor {
    /// Load `<data>/components` once; bad component files are listed, not fatal.
    pub fn ensure_library(&mut self, data_dir: &Path) {
        if self.library.is_none() {
            let (lib, errs) = ComponentLibrary::scan_lenient(data_dir.join("components"));
            self.lib_errors = errs.iter().map(|e| e.to_string()).collect();
            self.library = Some(lib);
        }
    }

    pub fn open_dialog(&mut self, save: bool) {
        self.dialog = Some(FileDialog {
            save,
            path: "pinboard_project.json".into(),
            error: None,
        });
    }
}

pub fn led_rgb(c: LedColor) -> Color32 {
    match c {
        LedColor::Red => Color32::from_rgb(220, 40, 40),
        LedColor::Green => Color32::from_rgb(40, 190, 60),
        LedColor::Yellow => Color32::from_rgb(235, 200, 30),
        LedColor::Blue => Color32::from_rgb(50, 100, 230),
        LedColor::White => Color32::from_rgb(235, 235, 235),
    }
}

pub const LED_COLORS: [LedColor; 5] = [
    LedColor::Red,
    LedColor::Green,
    LedColor::Yellow,
    LedColor::Blue,
    LedColor::White,
];

/// "220", "4.7k", "1M".
pub fn fmt_ohm(v: f64) -> String {
    let (x, unit) = if v >= 1e6 {
        (v / 1e6, "M")
    } else if v >= 1e3 {
        (v / 1e3, "k")
    } else {
        (v, "")
    };
    let s = format!("{x:.2}");
    format!("{}{unit}", s.trim_end_matches('0').trim_end_matches('.'))
}

/// E12 values from 10 ohm to 8.2 Mohm.
pub fn e12_values() -> Vec<f64> {
    const BASE: [f64; 12] = [1.0, 1.2, 1.5, 1.8, 2.2, 2.7, 3.3, 3.9, 4.7, 5.6, 6.8, 8.2];
    let mut v = Vec::new();
    for d in 1..=6 {
        for b in BASE {
            v.push((b * 10f64.powi(d) * 10.0).round() / 10.0);
        }
    }
    v
}

/// Draw a component. `map` turns mm relative to pin 0 into screen points.
#[allow(clippy::too_many_arguments)]
pub fn paint_part(
    p: &egui::Painter,
    def: &Component,
    g: &Geom,
    map: &dyn Fn((f64, f64)) -> Pos2,
    px_per_mm: f32,
    tint: Option<Color32>,
    led: Option<LedColor>,
    label: Option<&str>,
    pressed: bool,
) {
    let fade = |c: Color32| tint.map_or(c, |t| t.gamma_multiply(0.8));
    let body = Rect::from_two_pos(
        map((g.center.0 - g.half.0, g.center.1 - g.half.1)),
        map((g.center.0 + g.half.0, g.center.1 + g.half.1)),
    );
    let c = map(g.center);
    match &def.behavior {
        Behavior::Jumper {} => {
            if let (Some(&a), Some(&b)) = (g.pins.first(), g.pins.last()) {
                let col = fade(Color32::from_rgb(40, 40, 40));
                p.line_segment(
                    [map(a), map(b)],
                    Stroke::new((px_per_mm * 1.2).max(2.0), col),
                );
            }
        }
        Behavior::Led { color, .. } => {
            let col = led_rgb(led.unwrap_or(*color));
            let r = body.width().min(body.height()) / 2.0;
            p.circle_filled(c, r, fade(col.gamma_multiply(0.85)));
            p.circle_stroke(c, r, Stroke::new(1.0, fade(Color32::from_gray(40))));
        }
        Behavior::Pushbutton { .. } => {
            let base = if pressed { 30 } else { 60 };
            p.rect_filled(body, 2.0, fade(Color32::from_gray(base)));
            let r = body.width().min(body.height()) * 0.28;
            p.circle_filled(
                c,
                r,
                fade(Color32::from_gray(if pressed { 90 } else { 150 })),
            );
        }
        _ => {
            p.rect_filled(body, 3.0, fade(Color32::from_rgb(214, 186, 140)));
            p.rect_stroke(body, 3.0, Stroke::new(1.0, fade(Color32::from_gray(90))));
        }
    }
    for &pin in &g.pins {
        p.circle_filled(
            map(pin),
            (px_per_mm * 0.45).clamp(1.5, 6.0),
            fade(Color32::from_gray(200)),
        );
    }
    if let Some(t) = label {
        if body.width() > 24.0 {
            p.text(
                c,
                Align2::CENTER_CENTER,
                t,
                FontId::proportional(11.0),
                Color32::BLACK,
            );
        }
    }
}

fn entry(ui: &mut egui::Ui, def: &Component, armed: bool) -> egui::Response {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 36.0), Sense::click_and_drag());
    let v = ui.visuals();
    if armed {
        ui.painter().rect_filled(rect, 3.0, v.selection.bg_fill);
    } else if resp.hovered() {
        ui.painter()
            .rect_filled(rect, 3.0, v.widgets.hovered.weak_bg_fill);
    }
    let g = Geom::of(def, Rotation::R0);
    let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for q in g.pins.iter().copied().chain([
        (g.center.0 - g.half.0, g.center.1 - g.half.1),
        (g.center.0 + g.half.0, g.center.1 + g.half.1),
    ]) {
        x0 = x0.min(q.0);
        y0 = y0.min(q.1);
        x1 = x1.max(q.0);
        y1 = y1.max(q.1);
    }
    let icon = Rect::from_min_size(rect.min + Vec2::new(4.0, 2.0), Vec2::new(60.0, 32.0));
    let s = (icon.width() as f64 / (x1 - x0).max(1.0))
        .min(icon.height() as f64 / (y1 - y0).max(1.0))
        .min(6.0);
    let off = (
        icon.center().x as f64 - s * (x0 + x1) / 2.0,
        icon.center().y as f64 - s * (y0 + y1) / 2.0,
    );
    let map = move |q: (f64, f64)| Pos2::new((off.0 + q.0 * s) as f32, (off.1 + q.1 * s) as f32);
    paint_part(
        &ui.painter().with_clip_rect(rect),
        def,
        &g,
        &map,
        s as f32,
        None,
        None,
        None,
        false,
    );
    ui.painter().text(
        Pos2::new(icon.right() + 8.0, rect.center().y),
        Align2::LEFT_CENTER,
        &def.component.display_name,
        FontId::proportional(14.0),
        v.text_color(),
    );
    resp.on_hover_text(&def.component.description)
}

/// Palette row of a breadboard preset: a small drawing, the name and the number of tie points.
fn breadboard_entry(ui: &mut egui::Ui, preset: &BreadboardPreset, armed: bool) -> egui::Response {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 36.0), Sense::click_and_drag());
    let v = ui.visuals();
    if armed {
        ui.painter().rect_filled(rect, 3.0, v.selection.bg_fill);
    } else if resp.hovered() {
        ui.painter()
            .rect_filled(rect, 3.0, v.widgets.hovered.weak_bg_fill);
    }
    let bb = preset.build();
    let icon = Rect::from_min_size(rect.min + Vec2::new(4.0, 6.0), Vec2::new(60.0, 24.0));
    let p = ui.painter();
    p.rect_filled(icon, 2.0, Color32::from_rgb(232, 230, 222));
    p.rect_stroke(icon, 2.0, Stroke::new(1.0, Color32::from_gray(140)));
    let dots = 12;
    for i in 0..dots {
        let x = icon.left() + 4.0 + (icon.width() - 8.0) * i as f32 / (dots - 1) as f32;
        for y in [0.3, 0.42, 0.58, 0.7] {
            p.circle_filled(
                Pos2::new(x, icon.top() + icon.height() * y),
                1.0,
                Color32::from_gray(70),
            );
        }
    }
    if bb.rail_len > 0 {
        for (y, c) in [
            (0.1, Color32::from_rgb(214, 48, 48)),
            (0.9, Color32::from_rgb(48, 90, 214)),
        ] {
            let y = icon.top() + icon.height() * y;
            p.line_segment(
                [
                    Pos2::new(icon.left() + 3.0, y),
                    Pos2::new(icon.right() - 3.0, y),
                ],
                Stroke::new(1.0, c),
            );
        }
    }
    p.text(
        Pos2::new(icon.right() + 8.0, rect.center().y),
        Align2::LEFT_CENTER,
        preset.display_name(),
        FontId::proportional(14.0),
        v.text_color(),
    );
    resp.on_hover_text(format!(
        "{} tie points. Drag onto the canvas, or click and then click the canvas; R rotates.",
        bb.hole_count()
    ))
}

pub fn show(ui: &mut egui::Ui, cx: &mut UiCtx) {
    let st = &mut *cx.state;
    st.editor.ensure_library(cx.data_dir);
    let ctx = ui.ctx().clone();
    ui.heading("Components");
    ui.add(egui::TextEdit::singleline(&mut st.editor.search).hint_text("Search"));
    if let Some(name) = st.editor.armed.clone() {
        ui.horizontal(|ui| {
            ui.label(format!("Click the board to place {name}"));
            if ui.small_button("Cancel").clicked() {
                st.editor.armed = None;
            }
        });
    }
    if let Some(preset) = st.editor.armed_breadboard.clone() {
        ui.horizontal(|ui| {
            ui.label(format!(
                "Click the canvas to place {} (R rotates)",
                preset.display_name()
            ));
            if ui.small_button("Cancel").clicked() {
                st.editor.armed_breadboard = None;
            }
        });
    }
    for e in &st.editor.lib_errors {
        ui.colored_label(ui.visuals().warn_fg_color, e);
    }
    let q = st.editor.search.trim().to_lowercase();
    let mut cats: BTreeMap<String, Vec<Component>> = BTreeMap::new();
    if let Some(lib) = &st.editor.library {
        for n in lib.names() {
            let Some(c) = lib.get(n) else { continue };
            let hit = q.is_empty()
                || c.name().to_lowercase().contains(&q)
                || c.component.display_name.to_lowercase().contains(&q)
                || c.component.category.to_lowercase().contains(&q);
            if hit {
                cats.entry(c.component.category.clone())
                    .or_default()
                    .push(c.clone());
            }
        }
    }
    let show_bb = q.is_empty() || q.contains("breadboard") || "breadboard".contains(&q);
    egui::ScrollArea::vertical()
        .max_height((ui.available_height() - 190.0).max(80.0))
        .show(ui, |ui| {
            if show_bb {
                egui::CollapsingHeader::new("Breadboards")
                    .default_open(true)
                    .show(ui, |ui| {
                        for preset in BreadboardPreset::all() {
                            let armed = st.editor.armed_breadboard.as_ref() == Some(&preset);
                            let r = breadboard_entry(ui, &preset, armed);
                            if r.drag_started() {
                                egui::DragAndDrop::set_payload(
                                    &ctx,
                                    BreadboardDrag(preset.clone()),
                                );
                            }
                            if r.clicked() {
                                st.editor.armed_breadboard = (!armed).then(|| preset.clone());
                                st.editor.armed = None;
                                st.editor.tool = Tool::Select;
                                st.editor.armed_bb_rotation = 0;
                            }
                        }
                    });
            }
            for (cat, defs) in &cats {
                egui::CollapsingHeader::new(cat)
                    .default_open(true)
                    .show(ui, |ui| {
                        for def in defs {
                            let armed = st.editor.armed.as_deref() == Some(def.name());
                            let r = entry(ui, def, armed);
                            if r.drag_started() {
                                egui::DragAndDrop::set_payload(
                                    &ctx,
                                    PaletteDrag(def.name().to_string()),
                                );
                            }
                            if r.clicked() {
                                st.editor.armed = (!armed).then(|| def.name().to_string());
                                st.editor.armed_breadboard = None;
                                st.editor.tool = Tool::Select;
                                st.editor.armed_rotation = Rotation::R0;
                            }
                        }
                    });
            }
            if cats.is_empty() {
                ui.weak("No components match.");
            }
        });
    ui.separator();
    properties(ui, cx);
    file_dialog(&ctx, cx);
}

fn properties(ui: &mut egui::Ui, cx: &mut UiCtx) {
    let st = &mut *cx.state;
    let (ed, project) = (&mut st.editor, &mut st.project);
    match ed.selection.clone() {
        Selection::None => {
            ui.weak("Select a part or wire to edit it.");
        }
        Selection::Wire(i) => {
            ui.label(format!("Wire {}", i + 1));
            let cur = project.wire_color(i);
            ui.horizontal_wrapped(|ui| {
                for (n, (name, (r, g, b))) in WIRE_COLORS.iter().enumerate() {
                    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::click());
                    ui.painter()
                        .rect_filled(rect, 3.0, Color32::from_rgb(*r, *g, *b));
                    if n == cur {
                        let s = Stroke::new(2.0, ui.visuals().text_color());
                        ui.painter().rect_stroke(rect.expand(1.0), 3.0, s);
                    }
                    if resp.on_hover_text(*name).clicked() && n != cur {
                        ed.history.record(project);
                        project.set_wire_color(i, n);
                    }
                }
            });
            if ui.button("Delete wire").clicked() {
                ed.history.record(project);
                project.remove_wire(i);
                ed.selection = Selection::None;
            }
        }
        Selection::Breadboard(id) => {
            let Some(spec) = project.breadboard(id).cloned() else {
                ed.selection = Selection::None;
                return;
            };
            ui.label(format!("{} (#{})", spec.preset.display_name(), id + 1));
            ui.weak(format!(
                "{} tie points, turned {} degrees. Drag to move, R to rotate.",
                spec.build().hole_count(),
                u32::from(spec.rotation % 4) * 90
            ));
            if ui.button("Delete (with its parts and wires)").clicked() {
                ed.history.record(project);
                project.remove_breadboard(spec.id);
                ed.selection = Selection::None;
            }
        }
        Selection::Part(id) => {
            let Some(part) = project.part(&id).cloned() else {
                ed.selection = Selection::None;
                return;
            };
            let Some(def) = ed
                .library
                .as_ref()
                .and_then(|l| l.get(&part.component))
                .cloned()
            else {
                ui.label(format!("{id}: unknown component {}", part.component));
                return;
            };
            ui.label(format!("{} ({id})", def.component.display_name));
            match &def.behavior {
                Behavior::Resistor { resistance_ohm } => {
                    let mut v = part.resistance_ohm.unwrap_or(*resistance_ohm);
                    let mut chosen = None;
                    egui::ComboBox::from_label("E12")
                        .selected_text(format!("{} ohm", fmt_ohm(v)))
                        .show_ui(ui, |ui| {
                            for e in e12_values() {
                                if ui.selectable_label(e == v, fmt_ohm(e)).clicked() {
                                    chosen = Some(e);
                                }
                            }
                        });
                    let r = ui.add(
                        egui::DragValue::new(&mut v)
                            .range(0.1..=1e9)
                            .speed(1.0)
                            .suffix(" ohm"),
                    );
                    if chosen.is_some() || r.gained_focus() || r.drag_started() {
                        ed.history.record(project);
                    }
                    if r.changed() || chosen.is_some() {
                        if let Some(p) = project.part_mut(&id) {
                            p.resistance_ohm = Some(chosen.unwrap_or(v).clamp(0.1, 1e9));
                        }
                    }
                }
                Behavior::Led { color, .. } => {
                    let cur = part.color.unwrap_or(*color);
                    egui::ComboBox::from_label("Color")
                        .selected_text(format!("{cur:?}"))
                        .show_ui(ui, |ui| {
                            for c in LED_COLORS {
                                if ui.selectable_label(c == cur, format!("{c:?}")).clicked() {
                                    ed.history.record(project);
                                    if let Some(p) = project.part_mut(&id) {
                                        p.color = Some(c);
                                    }
                                }
                            }
                        });
                }
                Behavior::Pushbutton { .. } => {
                    ui.weak("While running, hold the mouse on it to press.");
                }
                _ => {}
            }
            ui.horizontal(|ui| {
                if ui.button("Rotate (R)").clicked() {
                    ed.history.record(project);
                    if let Some(p) = project.part_mut(&id) {
                        p.rotation = p.rotation.cw();
                    }
                }
                if ui.button("Delete").clicked() {
                    ed.history.record(project);
                    project.remove_part(&id);
                    ed.selection = Selection::None;
                }
            });
        }
    }
}

/// Load a project file into `st` (board, hex path, canvas) and remember it as the last project.
pub fn open_project(st: &mut AppState, path: &Path) -> Result<(), String> {
    let (p, warning) = Project::load(path, &st.board)?;
    st.board = p.board.clone();
    if !p.hex_path.is_empty() {
        st.hex_path = p.hex_path.clone();
    }
    st.project = p;
    st.canvas.autofit.reset();
    st.editor.history.clear();
    st.editor.selection = Selection::None;
    st.editor.wire_start = None;
    st.editor.message = warning;
    st.last_project = Some(path.display().to_string());
    Ok(())
}

/// Text-path dialog for Save/Open project (no native dialog dependency).
fn file_dialog(ctx: &egui::Context, cx: &mut UiCtx) {
    let st = &mut *cx.state;
    let Some(mut d) = st.editor.dialog.take() else {
        return;
    };
    let mut keep = true;
    let mut go = false;
    egui::Window::new(if d.save {
        "Save project"
    } else {
        "Open project"
    })
    .collapsible(false)
    .show(ctx, |ui| {
        ui.label("File path:");
        let r = ui.add(egui::TextEdit::singleline(&mut d.path).desired_width(320.0));
        if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            go = true;
        }
        if let Some(e) = &d.error {
            ui.colored_label(ui.visuals().error_fg_color, e);
        }
        ui.horizontal(|ui| {
            go |= ui.button(if d.save { "Save" } else { "Open" }).clicked();
            keep &= !ui.button("Cancel").clicked();
        });
    });
    if go {
        let path = Path::new(d.path.trim());
        let res = if d.save {
            st.project.hex_path = st.hex_path.clone();
            st.project.save(path).map(|()| {
                st.last_project = Some(path.display().to_string());
            })
        } else {
            open_project(st, path)
        };
        match res {
            Ok(()) => keep = false,
            Err(e) => d.error = Some(e),
        }
    }
    if keep {
        st.editor.dialog = Some(d);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ohm_format() {
        assert_eq!(fmt_ohm(220.0), "220");
        assert_eq!(fmt_ohm(4700.0), "4.7k");
        assert_eq!(fmt_ohm(1e6), "1M");
        assert_eq!(fmt_ohm(10_000.0), "10k");
    }

    #[test]
    fn e12_is_sorted_and_clean() {
        let v = e12_values();
        assert!(v.windows(2).all(|w| w[0] < w[1]));
        assert!(v.contains(&220.0) && v.contains(&4700.0) && v.contains(&10_000.0));
    }
}
