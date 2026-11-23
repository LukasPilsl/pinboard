//! Placeholder panels. Each function is owned by one later worker: replace the body, or move
//! it to its own file under `ui/` and update the call in `app.rs`.
use super::UiCtx;

/// Left panel: component palette, properties of the selection (`ui/palette.rs`).
pub fn palette_placeholder(ui: &mut egui::Ui, cx: &mut UiCtx) {
    super::palette::show(ui, cx);
}

/// Bottom serial monitor panel (`ui/serial.rs`).
pub fn serial_placeholder(ui: &mut egui::Ui, cx: &mut UiCtx) {
    super::serial::show(ui, cx);
}

/// Program info, compatibility check and sketch source (see `code.rs`).
pub fn code_placeholder(ui: &mut egui::Ui, cx: &mut UiCtx) {
    super::code::show(ui, cx);
}
