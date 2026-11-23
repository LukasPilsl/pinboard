//! Program mode toolbar: brand + mode switch, Verify/Upload, board+port, monitor toggles.
use super::DrawerTab;
use crate::ui::icons::{self, Icon};
use crate::ui::{shell, UiCtx};

pub const BOARD_PORT_LABEL: &str = "Pinboard virtual board (Uno) - virtual port";
pub const NO_BACKEND: &str = "Compile backend not connected yet";

pub fn show(ui: &mut egui::Ui, cx: &mut UiCtx) {
    ui.horizontal_centered(|ui| {
        shell::brand_and_mode(ui, &mut cx.state.mode);
        ui.add_space(12.0);
        // Extension point: Verify -> compile only; Upload -> compile + load into the emulator.
        if icons::round_button(ui, Icon::Check, "Verify", true).clicked() {
            shell::push_toast(cx.state, ui.ctx(), NO_BACKEND);
        }
        if icons::round_button(ui, Icon::Arrow, "Upload", true).clicked() {
            shell::push_toast(cx.state, ui.ctx(), NO_BACKEND);
        }
        ui.add_space(8.0);
        // Extension point: list real boards/ports here once Phases 5-6 exist.
        egui::ComboBox::from_id_salt("program_board_port")
            .selected_text(BOARD_PORT_LABEL)
            .width(300.0)
            .show_ui(ui, |ui| {
                let _ = ui.selectable_label(true, BOARD_PORT_LABEL);
            });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            shell::theme_toggle(ui, &mut cx.state.theme);
            let (open, tab) = (
                &mut cx.state.panels.program_drawer_open,
                &mut cx.state.program_ui.drawer,
            );
            for (icon, which, tip) in [
                (Icon::Plot, DrawerTab::SerialPlotter, "Serial Plotter"),
                (Icon::Magnifier, DrawerTab::SerialMonitor, "Serial Monitor"),
            ] {
                let selected = *open && *tab == which;
                if icons::flat_button(ui, icon, tip, selected, true).clicked() {
                    // Clicking the active one closes the drawer, like the IDE.
                    *open = !selected;
                    *tab = which;
                }
            }
        });
    });
}
