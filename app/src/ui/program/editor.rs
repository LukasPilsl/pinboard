//! Editor area: tab strip + code view. PLACEHOLDER: read-only monospace text with line
//! numbers. The editor worker replaces `show` (keep the tab strip call).
use crate::ui::{shell, theme, UiCtx};

pub fn show(ui: &mut egui::Ui, cx: &mut UiCtx) {
    let t = theme::tokens(ui.ctx());
    egui::Frame::none()
        .fill(t.panel)
        .inner_margin(egui::Margin::symmetric(8.0, 0.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let name = cx
                .state
                .program_ui
                .open
                .as_ref()
                .map_or("sketch.ino", |o| o.name.as_str());
            let mut cur = 0usize;
            shell::tab_strip(ui, &mut cur, &[(0usize, name)]);
        });
    let Some(open) = cx.state.program_ui.open.as_ref() else {
        ui.add_space(24.0);
        ui.vertical_centered(|ui| ui.weak("No sketch open."));
        return;
    };
    egui::Frame::none()
        .fill(t.editor_bg)
        .inner_margin(egui::Margin::same(8.0))
        .show(ui, |ui| {
            egui::ScrollArea::both()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = 12.0;
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(&open.numbers)
                                    .monospace()
                                    .color(t.line_number),
                            )
                            .wrap_mode(egui::TextWrapMode::Extend),
                        );
                        let mut text: &str = &open.text;
                        ui.add(
                            egui::TextEdit::multiline(&mut text)
                                .font(egui::TextStyle::Monospace)
                                .frame(false)
                                .margin(egui::Margin::ZERO)
                                .desired_width(f32::INFINITY),
                        );
                    });
                });
        });
}
