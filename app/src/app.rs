//! Thin eframe shell: owns state + emulator handle, lays out the panels.
use crate::emulator::{EmulatorHandle, Snapshot};
use crate::state::{data_dir, AppState};
use crate::ui::serial::SerialLog;
use crate::ui::{self, UiCtx};
use std::path::PathBuf;

pub struct App {
    state: AppState,
    emu: EmulatorHandle,
    snap: Snapshot,
    data_dir: PathBuf,
    serial_log: SerialLog,
}

impl App {
    pub fn new() -> Self {
        App {
            state: AppState::default(),
            emu: EmulatorHandle::spawn(),
            snap: Snapshot::default(),
            data_dir: data_dir(),
            serial_log: SerialLog::default(),
        }
    }
}

impl Default for App {
    fn default() -> Self {
        Self::new()
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.snap = self.emu.snapshot();
        self.serial_log.extend(&self.snap.serial_tx);
        self.state.running = self.snap.running;
        let mut cx = UiCtx {
            state: &mut self.state,
            emu: &self.emu,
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
        egui::CentralPanel::default().show(ctx, |ui| ui::panels::canvas_placeholder(ui, &mut cx));
        // Poll the snapshot at ~30 Hz while running; idle repaints only on input.
        if self.snap.running {
            ctx.request_repaint_after(std::time::Duration::from_millis(33));
        }
    }
}
