//! Friendly panel shown in the Output drawer when arduino-cli or the AVR core is missing.
//! Never installs anything and never touches the network: it only explains.
use super::build::SetupIssue;
use crate::ui::theme;

pub const CORE_INSTALL_CMD: &str = "arduino-cli core install arduino:avr";

pub fn title(issue: SetupIssue) -> &'static str {
    match issue {
        SetupIssue::CliMissing => "Arduino CLI not found",
        SetupIssue::CoreMissing => "Install the Arduino AVR core",
    }
}

/// Lines of instruction (plain text, one step per line).
pub fn steps(issue: SetupIssue) -> Vec<String> {
    match issue {
        SetupIssue::CliMissing => vec![
            "Pinboard compiles sketches with arduino-cli, which it did not find.".into(),
            "1. Install the Arduino IDE 2 (it ships arduino-cli), or install arduino-cli.".into(),
            "2. Or point the environment variable PINBOARD_ARDUINO_CLI at the arduino-cli executable.".into(),
            "3. Press Re-check.".into(),
        ],
        SetupIssue::CoreMissing => vec![
            "The board package for the Uno and Mega 2560 is not installed.".into(),
            "Install it with the Arduino IDE (Boards Manager: \"Arduino AVR Boards\") or run this command yourself:".into(),
        ],
    }
}

/// Draws the panel; returns true when Re-check was pressed.
pub fn show(ui: &mut egui::Ui, issue: SetupIssue) -> bool {
    let t = theme::tokens(ui.ctx());
    let mut recheck = false;
    egui::Frame::none()
        .stroke(egui::Stroke::new(1.0, t.warn))
        .rounding(6.0)
        .inner_margin(egui::Margin::same(12.0))
        .show(ui, |ui| {
            ui.colored_label(t.warn, egui::RichText::new(title(issue)).strong());
            ui.add_space(4.0);
            for l in steps(issue) {
                ui.label(l);
            }
            if issue == SetupIssue::CoreMissing {
                ui.horizontal(|ui| {
                    ui.monospace(CORE_INSTALL_CMD);
                    if ui.small_button("Copy").clicked() {
                        ui.ctx().copy_text(CORE_INSTALL_CMD.to_string());
                    }
                });
                ui.weak("Pinboard never installs anything by itself.");
            }
            ui.add_space(6.0);
            if ui.button("Re-check").clicked() {
                recheck = true;
            }
        });
    recheck
}
