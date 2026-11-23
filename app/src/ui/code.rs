//! Code panel: the loaded hex's info, flash usage, board compatibility, the sketch found next
//! to it (read-only) and a disassembly listing. Compiling stays in the Arduino IDE.
use super::{toolbar, UiCtx};
use crate::program::{ProgramView, VectorKind, SOURCE_MAX_LINES};
use crate::state::RECENT_MAX;
use egui::{Color32, RichText};
use std::path::{Path, PathBuf};

const ORANGE: Color32 = Color32::from_rgb(255, 165, 0);
/// Browse listing cap (`.hex` files in the folder of the current path).
const BROWSE_MAX: usize = 200;
/// Read at most this many directory entries when browsing.
const BROWSE_SCAN_MAX: usize = 5000;

pub fn show(ui: &mut egui::Ui, cx: &mut UiCtx) {
    ui.heading("Program");
    let mut open = false;
    let mut pick: Option<String> = None;

    ui.horizontal(|ui| {
        ui.label("Hex:");
        ui.add(egui::TextEdit::singleline(&mut cx.state.hex_path).desired_width(180.0));
        if ui.button("Open").clicked() {
            open = true;
        }
    });

    egui::CollapsingHeader::new("Browse folder")
        .default_open(false)
        .show(ui, |ui| {
            let entries = browse_list(&cx.state.hex_path);
            if entries.is_empty() {
                ui.label("No .hex files in this folder.");
            }
            for (name, full) in entries {
                if ui.selectable_label(false, name).clicked() {
                    pick = Some(full);
                }
            }
        });

    ui.label("Recent files:");
    if cx.state.recent_files.is_empty() {
        ui.label("None yet.");
    }
    for path in cx.state.recent_files.iter().take(RECENT_MAX) {
        if ui.selectable_label(false, path.as_str()).clicked() {
            pick = Some(path.clone());
        }
    }

    if let Some(path) = pick {
        cx.state.hex_path = path;
        open = true;
    }
    if open {
        // Same path as the toolbar Load button: reads, inspects and sends the program.
        toolbar::load(cx);
    }

    ui.separator();
    if cx.state.hex_path.is_empty() {
        ui.label("No hex file loaded.");
        return;
    }
    match cx
        .state
        .program
        .as_ref()
        .filter(|v| v.hex_path == cx.state.hex_path && v.board == cx.state.board)
    {
        None => {
            ui.label("Not inspected yet: press Open (or Load in the toolbar).");
        }
        Some(view) => show_view(ui, view),
    }
}

fn show_view(ui: &mut egui::Ui, view: &ProgramView) {
    let info = &view.info;
    if !info.fits_board {
        ui.label(
            RichText::new("Program does not match this board")
                .color(Color32::LIGHT_RED)
                .strong(),
        );
    }
    for w in &info.warnings {
        let color = if info.fits_board {
            ORANGE
        } else {
            Color32::LIGHT_RED
        };
        ui.label(RichText::new(w.as_str()).color(color));
    }

    egui::Grid::new("program_info")
        .num_columns(2)
        .striped(true)
        .show(ui, |ui| {
            row(ui, "Board", view.board.as_str());
            row(ui, "Image size", format!("{} bytes", info.size));
            row(ui, "Programmed", format!("{} bytes", info.programmed));
            row(ui, "Start", fmt_addr(info.start));
            row(ui, "End", fmt_addr(info.end));
            row(
                ui,
                "Largest gap",
                match info.largest_gap {
                    Some(g) => format!("0x{:04X}, {} bytes", g.start, g.len),
                    None => "none".to_string(),
                },
            );
            row(
                ui,
                "Reset vector",
                match info.reset_target {
                    Some(t) => format!("0x{t:04X}"),
                    None => "none".to_string(),
                },
            );
            row(ui, "Checksum (CRC-32)", format!("{:08X}", info.checksum));
        });

    if let (Some(flash), Some(pct)) = (info.flash_bytes, info.flash_used_pct) {
        let color = if info.size > flash {
            Color32::LIGHT_RED
        } else if pct > 90.0 {
            ORANGE
        } else {
            Color32::from_rgb(90, 160, 90)
        };
        let frac = (pct / 100.0).clamp(0.0, 1.0) as f32;
        ui.add(
            egui::ProgressBar::new(frac)
                .text(format!(
                    "{} / {} bytes of flash ({pct:.1}%)",
                    info.size, flash
                ))
                .fill(color),
        );
    }

    egui::CollapsingHeader::new(format!("Vector table ({} entries)", info.vectors.len()))
        .default_open(false)
        .show(ui, |ui| {
            egui::Grid::new("program_vectors")
                .num_columns(3)
                .striped(true)
                .show(ui, |ui| {
                    for v in &info.vectors {
                        ui.label(v.number.to_string());
                        ui.monospace(format!("{:04X}", v.word));
                        ui.label(describe_vector(v.kind));
                        ui.end_row();
                    }
                });
        });

    match &view.source {
        None => {
            ui.label("No sketch (.ino) found next to this hex.");
        }
        Some(src) => {
            egui::CollapsingHeader::new(format!("Sketch source: {}", src.path.display()))
                .default_open(false)
                .show(ui, |ui| {
                    if src.truncated {
                        ui.label(
                            RichText::new(format!("Showing the first {SOURCE_MAX_LINES} lines."))
                                .color(ORANGE),
                        );
                    }
                    numbered_rows(ui, "program_source", &src.lines);
                });
        }
    }

    egui::CollapsingHeader::new(format!(
        "Disassembly (first {} instructions)",
        view.disasm.len()
    ))
    .default_open(false)
    .show(ui, |ui| {
        let rows: Vec<String> = view
            .disasm
            .iter()
            .map(|d| {
                format!(
                    "{:06X}  {:<9} {:<8} {}",
                    d.addr, d.raw, d.mnemonic, d.operands
                )
            })
            .collect();
        numbered_rows(ui, "program_disasm", &rows);
    });
}

/// Scrollable, virtualised list of monospace rows with line numbers.
fn numbered_rows(ui: &mut egui::Ui, id: &str, lines: &[String]) {
    let height = ui.text_style_height(&egui::TextStyle::Monospace);
    egui::ScrollArea::vertical()
        .id_salt(id)
        .max_height(420.0)
        .auto_shrink([false, false])
        .show_rows(ui, height, lines.len(), |ui, range| {
            for (i, line) in lines.iter().enumerate().take(range.end).skip(range.start) {
                ui.monospace(format!("{:>5}  {}", i + 1, line));
            }
        });
}

fn row(ui: &mut egui::Ui, key: &str, value: impl Into<String>) {
    ui.label(key);
    ui.label(value.into());
    ui.end_row();
}

fn fmt_addr(a: Option<usize>) -> String {
    match a {
        Some(v) => format!("0x{v:04X}"),
        None => "none".to_string(),
    }
}

fn describe_vector(kind: VectorKind) -> String {
    match kind {
        VectorKind::Unused => "unused".to_string(),
        VectorKind::Jmp(t) => format!("JMP 0x{t:04X}"),
        VectorKind::Rjmp(t) => format!("RJMP 0x{t:04X}"),
        VectorKind::Other => "other".to_string(),
    }
}

/// `.hex` files in the folder of `hex_path`, as (file name, full path), sorted and capped.
fn browse_list(hex_path: &str) -> Vec<(String, String)> {
    let dir = match Path::new(hex_path).parent() {
        Some(p) if !p.as_os_str().is_empty() => p.to_path_buf(),
        _ => PathBuf::from("."),
    };
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .take(BROWSE_SCAN_MAX)
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.to_ascii_lowercase().ends_with(".hex"))
        .collect();
    names.sort();
    names.truncate(BROWSE_MAX);
    names
        .into_iter()
        .map(|n| {
            let full = dir.join(&n).to_string_lossy().into_owned();
            (n, full)
        })
        .collect()
}
