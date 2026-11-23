//! Placeholder panels. Each function is owned by one later worker: replace the body, or move
//! it to its own file under `ui/` and update the call in `app.rs`.
use super::UiCtx;

/// PLACEHOLDER (canvas worker): board + breadboard drawing.
pub fn canvas_placeholder(ui: &mut egui::Ui, cx: &mut UiCtx) {
    ui.heading("Canvas");
    ui.label("Placeholder: board and breadboard canvas goes here.");
    let pins = cx.snap.pins.iter().filter(|p| p.level).count();
    ui.label(format!("Pins currently high: {pins}"));
    if let Some(t) = cx.snap.toggles.get(13) {
        ui.label(format!("D13 changes: {t}"));
    }
}

/// PLACEHOLDER (component placement worker): component palette.
pub fn palette_placeholder(ui: &mut egui::Ui, _cx: &mut UiCtx) {
    ui.heading("Components");
    ui.label("Placeholder: component palette.");
}

/// PLACEHOLDER (serial monitor worker): serial output and input.
pub fn serial_placeholder(ui: &mut egui::Ui, cx: &mut UiCtx) {
    ui.heading("Serial monitor");
    ui.label("Placeholder: serial monitor. Raw TX output so far:");
    egui::ScrollArea::vertical()
        .stick_to_bottom(true)
        .show(ui, |ui| {
            ui.monospace(String::from_utf8_lossy(cx.serial_log));
        });
}

/// PLACEHOLDER (code panel worker): program/sketch info.
pub fn code_placeholder(ui: &mut egui::Ui, cx: &mut UiCtx) {
    ui.heading("Program");
    ui.label("Placeholder: code and program info.");
    if cx.state.hex_path.is_empty() {
        ui.label("No hex file loaded.");
    } else {
        ui.label(format!("Hex: {}", cx.state.hex_path));
    }
}
