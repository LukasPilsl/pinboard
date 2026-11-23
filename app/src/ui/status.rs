//! Bottom status bar: simulated time, emulation speed, errors.
use super::UiCtx;

pub fn show(ui: &mut egui::Ui, cx: &mut UiCtx) {
    ui.horizontal(|ui| {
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
            ui.colored_label(egui::Color32::LIGHT_RED, e);
        }
        if let Some(e) = &cx.snap.circuit_error {
            ui.separator();
            ui.colored_label(egui::Color32::LIGHT_RED, e);
        }
        for e in [&cx.state.build_error, &cx.state.settings_error]
            .into_iter()
            .flatten()
        {
            ui.separator();
            ui.colored_label(egui::Color32::LIGHT_RED, e);
        }
        if !cx.snap.circuit_warnings.is_empty() {
            ui.separator();
            ui.colored_label(
                egui::Color32::YELLOW,
                format!("overcurrent: {}", cx.snap.circuit_warnings.join(", ")),
            );
        }
        if let Some(e) = &cx.state.load_error {
            ui.separator();
            ui.colored_label(egui::Color32::LIGHT_RED, e);
        }
        if let Some(h) = &cx.state.status_hint {
            ui.separator();
            ui.weak(h);
        }
        if let Some(w) = &cx.state.load_warning {
            ui.separator();
            ui.colored_label(egui::Color32::from_rgb(255, 165, 0), w);
        }
    });
}
