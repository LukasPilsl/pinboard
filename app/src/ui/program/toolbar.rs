//! Program mode toolbar: brand + mode switch, Verify/Upload, board+port, monitor toggles.
use super::build::{self, Action};
use super::DrawerTab;
use crate::ui::icons::{self, Icon};
use crate::ui::{shell, UiCtx};

/// Read-only board entry: the selected Build-mode board, on the virtual port.
pub fn board_port_label(board: &str) -> String {
    format!(
        "Pinboard virtual board ({}) - virtual port",
        build::board_title(board)
    )
}

pub const VIRTUAL_COM_LABEL: &str = "Virtual serial port (for Arduino IDE) - coming soon";

pub fn show(ui: &mut egui::Ui, cx: &mut UiCtx) {
    let ctx = ui.ctx().clone();
    let busy = cx.state.program_ui.build.is_busy();
    if let Some(a) = build::shortcut(
        &ctx,
        cx.state.mode,
        cx.state.program_ui.modal_open || cx.state.editor.dialog.is_some(),
    ) {
        build::request(cx, &ctx, a);
    }
    ui.horizontal_centered(|ui| {
        shell::brand_and_mode(ui, &mut cx.state.mode);
        ui.add_space(12.0);
        if icons::round_button(ui, Icon::Check, "Verify (Ctrl/Cmd+R)", !busy).clicked() {
            build::request(cx, &ctx, Action::Verify);
        }
        if icons::round_button(ui, Icon::Arrow, "Upload (Ctrl/Cmd+U)", !busy).clicked() {
            build::request(cx, &ctx, Action::Upload);
        }
        if busy {
            ui.add(egui::Spinner::new().size(18.0));
            if icons::flat_button(ui, Icon::Close, "Cancel compile", false, true).clicked() {
                cx.state.program_ui.build.cancel();
            }
        }
        ui.add_space(8.0);
        let label = board_port_label(&cx.state.board);
        egui::ComboBox::from_id_salt("program_board_port")
            .selected_text(&label)
            .width(340.0)
            .show_ui(ui, |ui| {
                let _ = ui.selectable_label(true, &label);
                ui.add_enabled(false, egui::SelectableLabel::new(false, VIRTUAL_COM_LABEL));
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
