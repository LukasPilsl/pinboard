//! Bottom drawer of Program mode: Output, Problems, Serial Monitor, Serial Plotter.
//! Extension point: the compile worker fills Output/Problems from `toolchain::compile`.
use super::{monitor, plotter, DrawerTab};
use crate::ui::{shell, UiCtx};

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
        DrawerTab::Output => {
            ui.weak("No output yet. Verify or Upload will print the compiler output here.");
        }
        DrawerTab::Problems => {
            ui.weak("No problems.");
        }
        DrawerTab::SerialMonitor => monitor::show(ui, cx),
        DrawerTab::SerialPlotter => plotter::show(ui, cx),
    }
}
