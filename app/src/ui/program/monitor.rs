//! Serial Monitor tab. Extension point: the monitor worker may replace this with a richer view;
//! for now it mounts the existing `ui::serial::show`.
use crate::ui::UiCtx;

pub fn show(ui: &mut egui::Ui, cx: &mut UiCtx) {
    crate::ui::panels::serial_placeholder(ui, cx);
}
