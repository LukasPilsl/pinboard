//! Thin eframe shell: owns state + controller, lays out the panels.
use crate::controller::Controller;
use crate::emulator::Snapshot;
use crate::settings::{self, Settings};
use crate::state::{data_dir, AppState};
use crate::ui::serial::SerialLog;
use crate::ui::{self, UiCtx};
use std::path::PathBuf;

pub struct App {
    state: AppState,
    ctl: Controller,
    snap: Snapshot,
    data_dir: PathBuf,
    serial_log: SerialLog,
    settings_path: Option<PathBuf>,
    /// What the settings file currently holds (or was last attempted to hold).
    saved: Settings,
    started: bool,
}

impl App {
    pub fn new() -> Self {
        let settings_path = settings::settings_path();
        let saved = settings_path
            .as_deref()
            .map(settings::load)
            .unwrap_or_default();
        App {
            state: AppState::default(),
            ctl: Controller::new(),
            snap: Snapshot::default(),
            data_dir: data_dir(),
            serial_log: SerialLog::default(),
            settings_path,
            saved,
            started: false,
        }
    }

    /// First frame: reopen the last project and hex file if they still exist.
    fn autoload(&mut self) {
        let saved = self.saved.clone();
        let mut cx = UiCtx {
            state: &mut self.state,
            emu: &self.ctl.emu,
            snap: &self.snap,
            data_dir: &self.data_dir,
            serial_log: &mut self.serial_log,
        };
        if let Some(p) = saved.project_path.as_deref().map(std::path::Path::new) {
            if p.is_file() {
                if let Err(e) = ui::palette::open_project(cx.state, p) {
                    cx.state.settings_error = Some(format!("last project: {e}"));
                }
            }
        }
        if let Some(h) = saved
            .hex_path
            .filter(|h| !h.trim().is_empty() && std::path::Path::new(h).is_file())
        {
            cx.state.hex_path = h;
            ui::toolbar::load(&mut cx);
        }
    }

    fn persist_settings(&mut self) {
        let cur = Settings {
            project_path: self
                .state
                .last_project
                .clone()
                .or(self.saved.project_path.clone()),
            hex_path: self
                .state
                .last_hex
                .clone()
                .or(self.saved.hex_path.clone())
                .filter(|h| !h.trim().is_empty()),
        };
        if cur == self.saved {
            return;
        }
        if let Some(p) = &self.settings_path {
            self.state.settings_error = settings::save(p, &cur)
                .err()
                .map(|e| format!("settings not saved: {e}"));
        }
        self.saved = cur;
    }
}

impl Default for App {
    fn default() -> Self {
        Self::new()
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if !self.started {
            self.started = true;
            self.autoload();
        }
        self.snap = self.ctl.emu.snapshot();
        self.serial_log.extend(&self.snap.serial_tx);
        self.state.running = self.snap.running;
        if !self.snap.running {
            // Stop (or never started): no button stays held.
            self.state.editor.pressed = None;
        }
        let mut cx = UiCtx {
            state: &mut self.state,
            emu: &self.ctl.emu,
            snap: &self.snap,
            data_dir: &self.data_dir,
            serial_log: &mut self.serial_log,
        };
        egui::TopBottomPanel::top("toolbar").show(ctx, |ui| ui::toolbar::show(ui, &mut cx));
        egui::TopBottomPanel::bottom("status").show(ctx, |ui| ui::status::show(ui, &mut cx));
        egui::TopBottomPanel::bottom("serial")
            .resizable(true)
            .default_height(120.0)
            .show(ctx, |ui| ui::panels::serial_placeholder(ui, &mut cx));
        egui::SidePanel::left("palette")
            .resizable(true)
            .show(ctx, |ui| ui::panels::palette_placeholder(ui, &mut cx));
        egui::SidePanel::right("code")
            .resizable(true)
            .show(ctx, |ui| ui::panels::code_placeholder(ui, &mut cx));
        egui::CentralPanel::default().show(ctx, |ui| ui::canvas::show(ui, &mut cx));
        // Push project changes and held buttons to the emulator (cheap when unchanged).
        if let Some(lib) = self.state.editor.library.as_ref() {
            self.ctl.sync_circuit(&self.state.project, lib);
        }
        if self.state.build_error != self.ctl.build_error {
            self.state.build_error = self.ctl.build_error.clone();
        }
        self.ctl.sync_buttons(self.state.editor.pressed.as_deref());
        self.persist_settings();
        // Poll the snapshot at ~30 Hz while running; idle repaints only on input.
        if self.snap.running {
            ctx.request_repaint_after(std::time::Duration::from_millis(33));
        }
    }
}
