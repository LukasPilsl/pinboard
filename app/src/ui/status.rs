//! Bottom status bar: simulated time, emulation speed, errors.
use super::{theme, UiCtx};
use crate::state::Mode;

pub fn show(ui: &mut egui::Ui, cx: &mut UiCtx) {
    let t = theme::tokens(ui.ctx());
    ui.horizontal_centered(|ui| {
        if cx.state.program_ui.build.is_busy() {
            ui.add(egui::Spinner::new().size(12.0));
            ui.label("Compiling...");
            ui.separator();
        }
        ui.label(format!("Simulated time: {:.3} s", cx.snap.sim_seconds));
        ui.separator();
        ui.label(format!("{:.1} Mcycles/s", cx.snap.mcycles_per_s));
        ui.separator();
        ui.label(if cx.snap.running {
            "running"
        } else {
            "stopped"
        });
        if let Some(e) = &cx.snap.error {
            ui.separator();
            ui.colored_label(t.danger, e);
        }
        if let Some(e) = &cx.snap.circuit_error {
            ui.separator();
            ui.colored_label(t.danger, e);
        }
        for e in [&cx.state.build_error, &cx.state.settings_error]
            .into_iter()
            .flatten()
        {
            ui.separator();
            ui.colored_label(t.danger, e);
        }
        if !cx.snap.circuit_warnings.is_empty() {
            ui.separator();
            ui.colored_label(
                t.warn,
                format!("overcurrent: {}", cx.snap.circuit_warnings.join(", ")),
            );
        }
        if let Some(e) = &cx.state.load_error {
            ui.separator();
            ui.colored_label(t.danger, e);
        }
        if let Some(h) = &cx.state.status_hint {
            ui.separator();
            ui.weak(h);
        }
        if let Some(w) = &cx.state.load_warning {
            ui.separator();
            ui.colored_label(t.warn, w);
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let open = match cx.state.mode {
                Mode::Build => &mut cx.state.panels.build_drawer_open,
                Mode::Program => &mut cx.state.panels.program_drawer_open,
            };
            let label = if *open {
                "Serial Monitor v"
            } else {
                "Serial Monitor ^"
            };
            if ui.small_button(label).clicked() {
                *open = !*open;
                if *open && cx.state.mode == Mode::Program {
                    cx.state.program_ui.drawer = super::program::DrawerTab::SerialMonitor;
                }
            }
            if cx.state.mode == Mode::Program {
                ui.weak(super::program::toolbar::board_port_label(&cx.state.board));
            }
        });
    });
}
