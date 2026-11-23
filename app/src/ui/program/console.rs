//! Bottom drawer of Program mode: Output, Problems, Serial Monitor, Serial Plotter.
use super::build::{self, BuildState};
use super::{monitor, plotter, problems, setup_help, DrawerTab};
use crate::ui::{shell, theme, UiCtx};

pub fn show(ui: &mut egui::Ui, cx: &mut UiCtx) {
    shell::tab_strip(
        ui,
        &mut cx.state.program_ui.drawer,
        &[
            (DrawerTab::Output, "Output"),
            (DrawerTab::Problems, "Problems"),
            (DrawerTab::SerialMonitor, "Serial Monitor"),
            (DrawerTab::SerialPlotter, "Serial Plotter"),
        ],
    );
    ui.separator();
    match cx.state.program_ui.drawer {
        DrawerTab::Output => output(ui, cx),
        DrawerTab::Problems => problems::show(ui, cx),
        DrawerTab::SerialMonitor => monitor::show(ui, cx),
        DrawerTab::SerialPlotter => plotter::show(ui, cx),
    }
}

/// Colour class of an output line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineKind {
    Error,
    Warning,
    Plain,
}

pub fn line_kind(line: &str) -> LineKind {
    let l = line.to_ascii_lowercase();
    if l.contains("error") {
        LineKind::Error
    } else if l.contains("warning") {
        LineKind::Warning
    } else {
        LineKind::Plain
    }
}

fn output(ui: &mut egui::Ui, cx: &mut UiCtx) {
    let t = theme::tokens(ui.ctx());
    let mut recheck = false;
    if let Some(issue) = cx.state.program_ui.build.setup_issue() {
        recheck = setup_help::show(ui, issue);
        ui.add_space(6.0);
    }
    let b = &mut cx.state.program_ui.build;
    ui.horizontal(|ui| {
        if matches!(b.state, BuildState::Compiling { .. }) {
            ui.add(egui::Spinner::new().size(14.0));
        }
        ui.weak(b.state.label());
        if let Some(p) = b.upload_progress {
            ui.add(
                egui::ProgressBar::new(p)
                    .desired_width(160.0)
                    .text(if p >= 1.0 {
                        "Upload complete"
                    } else {
                        "Uploading"
                    }),
            );
        }
        if ui.small_button("Copy all").clicked() {
            ui.ctx().copy_text(b.output.join("\n"));
        }
        if ui.small_button("Clear").clicked() && !b.is_busy() {
            b.output.clear();
            b.upload_progress = None;
        }
    });
    if b.output.is_empty() && !recheck {
        ui.weak("No output yet. Verify (Ctrl/Cmd+R) or Upload (Ctrl/Cmd+U) prints here.");
    }
    let h = ui.text_style_height(&egui::TextStyle::Monospace);
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .stick_to_bottom(true)
        .show_rows(ui, h, b.output.len(), |ui, range| {
            for l in &b.output[range] {
                let col = match line_kind(l) {
                    LineKind::Error => t.danger,
                    LineKind::Warning => t.warn,
                    LineKind::Plain => t.text,
                };
                ui.add(
                    egui::Label::new(egui::RichText::new(l).monospace().color(col))
                        .wrap_mode(egui::TextWrapMode::Extend),
                );
            }
        });
    if recheck {
        let action = if cx.state.program_ui.build.last_was_upload {
            build::Action::Upload
        } else {
            build::Action::Verify
        };
        cx.state.program_ui.build.state = BuildState::Idle;
        let ctx = ui.ctx().clone();
        build::request(cx, &ctx, action);
    }
}
