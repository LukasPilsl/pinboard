//! Problems tab: diagnostics of the last Verify, click to jump to the line.
use crate::toolchain::diagnostics::{Diagnostic, Severity};
use crate::ui::{theme, UiCtx};

/// `file:line:col` (parts that are unknown are left out).
pub fn location(d: &Diagnostic) -> String {
    let mut s = d.file.clone().unwrap_or_default();
    if let Some(l) = d.line {
        s.push_str(&format!(":{l}"));
        if let Some(c) = d.col {
            s.push_str(&format!(":{c}"));
        }
    }
    s
}

pub fn show(ui: &mut egui::Ui, cx: &mut UiCtx) {
    let t = theme::tokens(ui.ctx());
    if cx.state.program_ui.diagnostics.is_empty() {
        ui.weak("No problems.");
        return;
    }
    let mut jump: Option<(String, u32, u32)> = None;
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for d in &cx.state.program_ui.diagnostics {
                let (icon, col) = match d.severity {
                    Severity::Error => ("x", t.danger),
                    Severity::Warning => ("!", t.warn),
                    Severity::Note => ("i", t.text_dim),
                };
                let loc = location(d);
                let r = ui
                    .horizontal(|ui| {
                        ui.colored_label(col, egui::RichText::new(icon).monospace().strong());
                        ui.label(&d.message);
                        if !loc.is_empty() {
                            ui.weak(&loc);
                        }
                    })
                    .response
                    .interact(egui::Sense::click());
                if r.clicked() {
                    if let (Some(f), Some(l)) = (&d.file, d.line) {
                        jump = Some((f.clone(), l, d.col.unwrap_or(1)));
                    }
                }
                r.on_hover_cursor(egui::CursorIcon::PointingHand);
            }
        });
    if let Some((f, l, c)) = jump {
        cx.state.program_ui.goto_line(&f, l, c);
    }
}
