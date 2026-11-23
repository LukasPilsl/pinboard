//! Program mode: an Arduino IDE 2 style environment (rail + side panel, tabbed editor,
//! bottom drawer, toolbar). Every file here is a placeholder with its final place in the
//! layout; the editor, compile/upload, serial monitor and plotter workers each replace one.
//!
//! | file         | owner / extension point                                         |
//! |--------------|-----------------------------------------------------------------|
//! | `toolbar.rs` | Verify / Upload (wire compile here), board+port, monitor toggles |
//! | `sidebar.rs` | activity rail + side panel (sketchbook, examples, boards)        |
//! | `editor.rs`  | tab strip + code editor (replace the read-only placeholder)      |
//! | `console.rs` | drawer tabs: Output, Problems, Serial Monitor, Serial Plotter    |
//! | `monitor.rs` | Serial Monitor tab body                                          |
//! | `plotter.rs` | Serial Plotter tab body                                          |
pub mod build;
pub mod console;
pub mod editor;
pub mod monitor;
pub mod plotter;
pub mod plotter_data;
pub mod problems;
pub mod setup_help;
pub mod sidebar;
pub mod toolbar;

use super::shell::ShellLayout;
use super::theme::{self, RAIL_W};
use super::UiCtx;
use crate::state::{PANEL_MAX_W, PANEL_MIN_W};
use crate::toolchain::diagnostics::Diagnostic;
use crate::toolchain::sketch::Example;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RailTab {
    #[default]
    Sketchbook,
    Examples,
    Boards,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum DrawerTab {
    #[default]
    Output,
    Problems,
    SerialMonitor,
    SerialPlotter,
}

/// The sketch shown in the editor tab.
#[derive(Debug, Clone, Default)]
pub struct OpenSketch {
    pub name: String,
    pub text: String,
    /// Pre-rendered line-number column (built once on open, not per frame).
    pub numbers: String,
}

/// Program mode UI state; lives in `AppState::program_ui`, never saved.
#[derive(Debug, Clone, Default)]
pub struct ProgramUi {
    pub rail: RailTab,
    pub drawer: DrawerTab,
    /// Repo examples, listed lazily once (None = not scanned yet).
    pub examples: Option<Vec<Example>>,
    pub open: Option<OpenSketch>,
    /// Serial monitor: row count frozen by Pause (None = live).
    pub mon_paused_rows: Option<usize>,
    /// Serial monitor / plotter: typed path for save / CSV export, and the last result.
    pub mon_path: String,
    pub plot_path: String,
    pub serial_status: String,
    /// Allow Save log / Export CSV to replace an existing file.
    pub mon_overwrite: bool,
    pub plot_overwrite: bool,
    /// Compile/upload state machine and Output text (compile worker; `build.rs`).
    pub build: build::BuildRunner,
    /// Compiler diagnostics of the last Verify, for the Problems tab and the editor gutter
    /// markers (the editor worker reads this: `file` is the sketch file name, `line`/`col`
    /// are 1-based). Cleared when a new compile starts.
    pub diagnostics: Vec<Diagnostic>,
    /// The saved drawer tab was applied to `drawer` (first frame only).
    pub drawer_restored: bool,
    /// A modal dialog is open: Verify/Upload shortcuts are ignored.
    pub modal_open: bool,
}

/// The sketch Verify/Upload compiles. `dir` is the saved sketch folder (None = never saved).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SketchSnapshot {
    pub name: String,
    pub dir: Option<PathBuf>,
    /// `(file name, text)`; the first is the main `.ino`.
    pub files: Vec<(String, String)>,
}

impl ProgramUi {
    /// SEAM (editor worker): the text Verify/Upload compiles. Return the CURRENT buffer
    /// text, including unsaved edits. The default reads the single placeholder tab; the
    /// editor worker replaces the body (keep the signature). With several files and a saved
    /// `dir` the folder is compiled as is (the editor must save first); with several files
    /// and no `dir` Verify asks the user to save.
    pub fn current_sketch(&self) -> Option<SketchSnapshot> {
        let o = self.open.as_ref()?;
        let name = o.name.trim_end_matches(".ino").to_string();
        Some(SketchSnapshot {
            files: vec![(format!("{name}.ino"), o.text.clone())],
            name,
            dir: None,
        })
    }

    /// SEAM (editor worker): select `file` at 1-based `line`/`col` in the editor (open the
    /// tab if needed, move the caret, scroll). Called when a Problems row is clicked.
    /// Default: no-op until the editor lands.
    pub fn goto_line(&mut self, _file: &str, _line: u32, _col: u32) {}
}

/// Rail, side panel, bottom drawer and editor. Top toolbar and status bar are added by `app.rs`.
pub fn show_body(ctx: &egui::Context, cx: &mut UiCtx, layout: &ShellLayout) {
    let t = theme::tokens(ctx);
    // Remember the drawer tab across launches.
    if !cx.state.program_ui.drawer_restored {
        cx.state.program_ui.drawer_restored = true;
        cx.state.program_ui.drawer = cx.state.panels.program_drawer_tab;
    }
    cx.state.panels.program_drawer_tab = cx.state.program_ui.drawer;
    sidebar::ensure_loaded(cx);
    egui::SidePanel::left("rail")
        .exact_width(RAIL_W)
        .resizable(false)
        .frame(theme::panel_frame(&t).inner_margin(egui::Margin::symmetric(6.0, 8.0)))
        .show(ctx, |ui| sidebar::rail(ui, cx));
    if layout.side_visible {
        let r = egui::SidePanel::left("side")
            .resizable(true)
            .default_width(layout.side_width)
            .width_range(PANEL_MIN_W..=PANEL_MAX_W)
            .frame(theme::panel_frame(&t))
            .show(ctx, |ui| sidebar::panel(ui, cx));
        cx.state.panels.side_width = r.response.rect.width();
    }
    if layout.drawer_visible {
        let r = egui::TopBottomPanel::bottom("program_drawer")
            .resizable(true)
            .default_height(layout.drawer_height)
            .height_range(crate::state::DRAWER_MIN_H..=crate::state::DRAWER_MAX_H)
            .frame(theme::panel_frame(&t))
            .show(ctx, |ui| console::show(ui, cx));
        cx.state.panels.program_drawer_height = r.response.rect.height();
    }
    egui::CentralPanel::default()
        .frame(theme::central_frame(&t).inner_margin(egui::Margin::same(0.0)))
        .show(ctx, |ui| editor::show(ui, cx));
}
