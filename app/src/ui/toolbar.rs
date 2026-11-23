//! Top toolbar: board selector, hex path, Run/Stop/Reset, speed.
use super::UiCtx;
use crate::emulator::Command;
use crate::program;
use crate::quickstart;
use crate::state::{board_toml, push_recent, BOARDS, MAX_SPEED, MIN_SPEED};
use pinboard_core::board::Board;

/// Read a hex file, returning a `hex: <path>: <reason>` message on failure.
pub fn read_hex(path: &str) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|e| format!("hex: {path}: {e}"))
}

/// Load the current board + hex into the emulator (paused).
pub fn load(cx: &mut UiCtx) {
    let hex = match read_hex(&cx.state.hex_path) {
        Ok(h) => {
            cx.state.load_error = None;
            h
        }
        Err(msg) => {
            // Keep the current session; do not load an empty program over it.
            cx.state.load_error = Some(msg);
            return;
        }
    };
    cx.state.last_hex = Some(cx.state.hex_path.clone());
    // Compatibility check: warn in the status bar, never block the load.
    cx.state.load_warning = None;
    push_recent(&mut cx.state.recent_files, &cx.state.hex_path);
    if let Ok(board) = Board::load(board_toml(cx.data_dir, &cx.state.board)) {
        let view = program::view(&cx.state.hex_path, &hex, &cx.state.board, &board);
        if !view.info.fits_board {
            cx.state.load_warning = Some(format!(
                "{} may not run on {}: {}",
                cx.state.hex_path,
                board.name,
                view.info.warnings.join("; ")
            ));
        }
        cx.state.program = Some(view);
    }
    cx.serial_log.clear();
    cx.state.running = false;
    cx.emu.send(Command::Load {
        board_toml: board_toml(cx.data_dir, &cx.state.board),
        hex,
    });
}

/// Blink demo: place the LED circuit when the canvas is empty, load blink for the board, run.
fn blink_demo(cx: &mut UiCtx) {
    let st = &mut *cx.state;
    st.editor.ensure_library(cx.data_dir);
    if st.project.components.is_empty() && st.project.wires.is_empty() {
        if st.project.board != st.board {
            st.load_error = Some("blink demo: board is still switching, try again".into());
            return;
        }
        let Some(lib) = st.editor.library.as_ref() else {
            return;
        };
        let before = st.project.clone();
        if let Err(e) = quickstart::place_blink_demo(&mut st.project, lib) {
            st.load_error = Some(format!("blink demo: {e}"));
            return;
        }
        st.editor.history.record(&before);
    }
    st.hex_path = quickstart::blink_hex(cx.data_dir, &st.board)
        .to_string_lossy()
        .into_owned();
    load(cx);
    if cx.state.load_error.is_none() {
        cx.emu.send(Command::Run);
    }
}

pub fn show(ui: &mut egui::Ui, cx: &mut UiCtx) {
    ui.horizontal(|ui| {
        ui.menu_button("File", |ui| {
            if ui.button("Save project...").clicked() {
                cx.state.editor.open_dialog(true);
                ui.close_menu();
            }
            if ui.button("Open project...").clicked() {
                cx.state.editor.open_dialog(false);
                ui.close_menu();
            }
        });
        let label = BOARDS
            .iter()
            .find(|b| b.0 == cx.state.board)
            .map_or("?", |b| b.1);
        let mut changed = false;
        egui::ComboBox::from_id_salt("board")
            .selected_text(label)
            .show_ui(ui, |ui| {
                for (id, name) in BOARDS {
                    changed |= ui
                        .selectable_value(&mut cx.state.board, id.to_string(), name)
                        .changed();
                }
            });
        ui.menu_button("Examples", |ui| {
            let list = quickstart::examples(cx.data_dir, &cx.state.board);
            if list.is_empty() {
                ui.weak("no firmware/out/*.hex for this board");
            }
            for (label, path) in list {
                if ui.button(label).clicked() {
                    cx.state.hex_path = path.to_string_lossy().into_owned();
                    load(cx);
                    ui.close_menu();
                }
            }
        });
        if ui
            .button("Blink demo")
            .on_hover_text("LED + 220 ohm on D13 (if the canvas is empty), load blink, run")
            .clicked()
        {
            blink_demo(cx);
        }
        ui.label("Hex:");
        ui.add(egui::TextEdit::singleline(&mut cx.state.hex_path).desired_width(240.0));
        if ui.button("Load").clicked() || changed {
            load(cx);
        }
        ui.separator();
        let loaded = cx.snap.loaded;
        if cx.snap.running {
            if ui.button("Stop").clicked() {
                cx.emu.send(Command::Stop);
            }
        } else if ui.add_enabled(loaded, egui::Button::new("Run")).clicked() {
            cx.emu.send(Command::Run);
        }
        if ui.add_enabled(loaded, egui::Button::new("Reset")).clicked() {
            cx.serial_log.clear();
            cx.emu.send(Command::Reset);
        }
        ui.separator();
        ui.label("Speed:");
        let r = ui.add(
            egui::Slider::new(&mut cx.state.speed, MIN_SPEED..=MAX_SPEED)
                .logarithmic(true)
                .suffix("x"),
        );
        if r.changed() {
            cx.emu.send(Command::SetSpeed(cx.state.speed));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::read_hex;

    #[test]
    fn read_hex_missing_file_reports_path() {
        let path = "/nonexistent/pinboard/missing.hex";
        let err = read_hex(path).unwrap_err();
        assert!(err.starts_with("hex: "), "bad prefix: {err}");
        assert!(err.contains(path), "missing path: {err}");
    }

    #[test]
    fn read_hex_valid_file_returns_content() {
        let path =
            std::env::temp_dir().join(format!("pinboard_read_hex_test_{}.hex", std::process::id()));
        std::fs::write(&path, ":00000001FF\n").unwrap();
        let got = read_hex(path.to_str().unwrap());
        let _ = std::fs::remove_file(&path);
        assert_eq!(got.unwrap(), ":00000001FF\n");
    }
}
