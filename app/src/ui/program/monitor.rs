//! Serial Monitor tab, Arduino IDE 2 style: message box with Send on top, scrolling output,
//! controls (autoscroll, timestamp, line ending, baud) in a bar at the bottom.
//! Shares its pure helpers and the output area with the Build mode drawer (`ui::serial`).
use crate::emulator::Command;
use crate::state::LineEnding;
use crate::ui::serial::{
    baud_mismatch_hint, draw_rows, ending_label, nearest_baud, outgoing_bytes, rows_text,
    usart_label, write_text, BAUD_RATES,
};
use crate::ui::{theme, UiCtx};

const ENDINGS: [LineEnding; 4] = [
    LineEnding::None,
    LineEnding::Newline,
    LineEnding::CarriageReturn,
    LineEnding::Both,
];

pub fn show(ui: &mut egui::Ui, cx: &mut UiCtx) {
    let t = theme::tokens(ui.ctx());
    let count = cx.snap.usart_count.max(1);
    let loaded = cx.snap.loaded;
    let emu = cx.emu;
    let settings = &mut cx.state.serial;
    settings.usart = settings.usart.min(count - 1);
    let usart = settings.usart;
    let sketch_baud = cx.snap.usart_baud.get(usart).copied().flatten();
    let log = &mut *cx.serial_log;
    let pu = &mut cx.state.program_ui;

    // Bottom bar first so the output takes the remaining height.
    egui::TopBottomPanel::bottom("monitor_bar")
        .frame(egui::Frame::none().inner_margin(egui::Margin::symmetric(0.0, 4.0)))
        .show_inside(ui, |ui| {
            if let Some(h) = baud_mismatch_hint(sketch_baud, settings.baud_pick) {
                ui.colored_label(t.danger, h);
            }
            ui.horizontal_wrapped(|ui| {
                ui.checkbox(&mut settings.auto_scroll, "Autoscroll");
                ui.checkbox(&mut settings.timestamps, "Show timestamp");
                ui.checkbox(&mut settings.hex, "Hex");
                egui::ComboBox::from_id_salt("mon_eol")
                    .selected_text(ending_label(settings.line_ending))
                    .show_ui(ui, |ui| {
                        for e in ENDINGS {
                            ui.selectable_value(&mut settings.line_ending, e, ending_label(e));
                        }
                    });
                let shown = settings
                    .baud_pick
                    .or(sketch_baud.map(nearest_baud))
                    .unwrap_or(9600);
                egui::ComboBox::from_id_salt("mon_baud")
                    .selected_text(format!("{shown} baud"))
                    .show_ui(ui, |ui| {
                        for b in BAUD_RATES {
                            ui.selectable_value(
                                &mut settings.baud_pick,
                                Some(b),
                                format!("{b} baud"),
                            );
                        }
                    });
                if count > 1 {
                    egui::ComboBox::from_id_salt("mon_usart")
                        .selected_text(usart_label(usart))
                        .show_ui(ui, |ui| {
                            for i in 0..count {
                                ui.selectable_value(&mut settings.usart, i, usart_label(i));
                            }
                        });
                }
                let paused = pu.mon_paused_rows.is_some();
                if ui.button(if paused { "Resume" } else { "Pause" }).clicked() {
                    pu.mon_paused_rows = if paused {
                        None
                    } else {
                        Some(log.lines(usart, settings.hex, settings.timestamps).len())
                    };
                }
                if ui.button("Copy all").clicked() {
                    let rows = log.lines(usart, settings.hex, settings.timestamps);
                    ui.ctx().copy_text(rows_text(rows));
                    pu.serial_status = "Copied".into();
                }
                ui.add(
                    egui::TextEdit::singleline(&mut pu.mon_path)
                        .hint_text("log file path")
                        .desired_width(150.0),
                );
                ui.checkbox(&mut pu.mon_overwrite, "Overwrite");
                if ui.button("Save log").clicked() {
                    let rows = log.lines(usart, settings.hex, settings.timestamps);
                    pu.serial_status =
                        match write_text(&pu.mon_path, &rows_text(rows), pu.mon_overwrite) {
                            Ok(()) => format!("Saved {}", pu.mon_path),
                            Err(e) => e.to_string(),
                        };
                }
                if ui.button("Clear output").clicked() {
                    log.clear();
                    pu.mon_paused_rows = None;
                }
                if !pu.serial_status.is_empty() {
                    ui.weak(&pu.serial_status);
                }
            });
        });

    ui.horizontal(|ui| {
        let width = (ui.available_width() - 60.0).max(120.0);
        let edit = ui.add_enabled(
            loaded,
            egui::TextEdit::singleline(&mut settings.input)
                .hint_text("Message (Enter to send message to the board)")
                .desired_width(width),
        );
        let enter = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        let clicked = ui.add_enabled(loaded, egui::Button::new("Send")).clicked();
        if enter || clicked {
            let bytes = outgoing_bytes(&settings.input, settings.line_ending);
            if !bytes.is_empty() {
                emu.send(Command::SerialRx {
                    index: usart,
                    bytes,
                });
            }
            settings.input.clear();
        }
        if enter {
            edit.request_focus();
        }
    });

    let rows = log.lines(usart, settings.hex, settings.timestamps);
    if rows.is_empty() {
        ui.weak("No output yet.");
    }
    draw_rows(ui, rows, pu.mon_paused_rows, settings.auto_scroll);
}
