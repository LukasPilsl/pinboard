//! Thin eframe shell: owns state + controller, lays out the panels.
use crate::controller::Controller;
use crate::emulator::Snapshot;
use crate::settings::{self, Settings};
use crate::state::{data_dir, AppState, Mode};
use crate::ui::serial::SerialLog;
use crate::ui::shell::{self, ShellLayout};
use crate::ui::theme::{self, Tokens};
use crate::ui::{self, UiCtx};
use std::path::PathBuf;

pub struct App {
    pub(crate) state: AppState,
    ctl: Controller,
    snap: Snapshot,
    data_dir: PathBuf,
    serial_log: SerialLog,
    settings_path: Option<PathBuf>,
    /// What the settings file currently holds (or was last attempted to hold).
    saved: Settings,
    started: bool,
    dragging: bool,
    /// Theme last pushed to egui (re-applied only when the choice changes).
    applied_theme: Option<crate::state::ThemeChoice>,
}

impl App {
    pub fn new() -> Self {
        let settings_path = settings::settings_path();
        let saved = settings_path
            .as_deref()
            .map(settings::load)
            .unwrap_or_default();
        Self::from_settings(settings_path, saved)
    }

    /// Default settings, no settings file, no autoload: independent of the machine state.
    #[cfg(test)]
    pub(crate) fn for_test() -> Self {
        let mut app = Self::from_settings(None, Settings::default());
        app.started = true; // skips the first-frame autoload
        app
    }

    fn from_settings(settings_path: Option<PathBuf>, saved: Settings) -> Self {
        let state = AppState {
            mode: saved.mode,
            theme: saved.theme,
            panels: saved.panels.clone().sanitized(),
            ..AppState::default()
        };
        App {
            state,
            ctl: Controller::new(),
            snap: Snapshot::default(),
            data_dir: data_dir(),
            serial_log: SerialLog::default(),
            settings_path,
            saved,
            started: false,
            dragging: false,
            applied_theme: None,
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
            mode: self.state.mode,
            theme: self.state.theme,
            panels: self.state.panels.clone(),
        };
        if cur == self.saved {
            return;
        }
        // Do not rewrite the file on every frame of a panel drag.
        if self.dragging {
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

impl App {
    /// Build mode: palette (with the properties of the selection), canvas, serial drawer.
    fn build_body(ctx: &egui::Context, cx: &mut UiCtx, layout: &ShellLayout, t: &Tokens) {
        if layout.drawer_visible {
            let r = egui::TopBottomPanel::bottom("serial")
                .resizable(true)
                .default_height(layout.drawer_height)
                .height_range(crate::state::DRAWER_MIN_H..=crate::state::DRAWER_MAX_H)
                .frame(theme::panel_frame(t))
                .show(ctx, |ui| ui::panels::serial_placeholder(ui, cx));
            cx.state.panels.build_drawer_height = r.response.rect.height();
        }
        if layout.side_visible {
            let r = egui::SidePanel::left("palette")
                .resizable(true)
                .default_width(layout.side_width)
                .width_range(crate::state::PANEL_MIN_W..=crate::state::PANEL_MAX_W)
                .frame(theme::panel_frame(t))
                .show(ctx, |ui| ui::panels::palette_placeholder(ui, cx));
            cx.state.panels.palette_width = r.response.rect.width();
        }
        egui::CentralPanel::default()
            .frame(theme::central_frame(t).inner_margin(egui::Margin::same(0.0)))
            .show(ctx, |ui| ui::canvas::show(ui, cx));
    }
}

impl Default for App {
    fn default() -> Self {
        Self::new()
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.frame(ctx);
    }
}

impl App {
    /// One UI frame (separate from `eframe::App::update` so tests can run it headless).
    pub(crate) fn frame(&mut self, ctx: &egui::Context) {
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
        if self.applied_theme != Some(self.state.theme) {
            theme::apply(ctx, &Tokens::for_choice(self.state.theme));
            self.applied_theme = Some(self.state.theme);
        }
        if let Some(m) = shell::mode_shortcut(ctx) {
            self.state.set_mode(m);
        }
        let t = theme::tokens(ctx);
        let layout = ShellLayout::for_mode(
            self.state.mode,
            &self.state.panels,
            ctx.screen_rect().size(),
        );
        let mut cx = UiCtx {
            state: &mut self.state,
            emu: &self.ctl.emu,
            snap: &self.snap,
            data_dir: &self.data_dir,
            serial_log: &mut self.serial_log,
        };
        ui::program::build::drive(&mut cx, ctx);
        let mode = cx.state.mode;
        egui::TopBottomPanel::top("toolbar")
            .exact_height(theme::TOOLBAR_H)
            .frame(theme::panel_frame(&t))
            .show(ctx, |ui| match mode {
                Mode::Build => ui::toolbar::show(ui, &mut cx),
                Mode::Program => ui::program::toolbar::show(ui, &mut cx),
            });
        egui::TopBottomPanel::bottom("status")
            .exact_height(theme::STATUS_H)
            .frame(theme::panel_frame(&t))
            .show(ctx, |ui| ui::status::show(ui, &mut cx));
        match mode {
            Mode::Build => Self::build_body(ctx, &mut cx, &layout, &t),
            Mode::Program => ui::program::show_body(ctx, &mut cx, &layout),
        }
        shell::show_toast(ctx, cx.state);
        // Push project changes and held buttons to the emulator (cheap when unchanged).
        if let Some(lib) = self.state.editor.library.as_ref() {
            self.ctl.sync_circuit(&self.state.project, lib);
        }
        if self.state.build_error != self.ctl.build_error {
            self.state.build_error = self.ctl.build_error.clone();
        }
        self.ctl.sync_buttons(self.state.editor.pressed.as_deref());
        self.dragging = ctx.input(|i| i.pointer.any_down());
        self.persist_settings();
        // Poll the snapshot at ~30 Hz while running; idle repaints only on input.
        if self.snap.running {
            ctx.request_repaint_after(std::time::Duration::from_millis(33));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::ThemeChoice;

    #[test]
    fn shell_renders_headless_in_both_modes_and_themes() {
        let ctx = egui::Context::default();
        let mut app = App::for_test();
        for (w, h) in [(1280.0, 800.0), (700.0, 380.0), (0.0, 0.0)] {
            for mode in Mode::ALL {
                for theme in [ThemeChoice::Dark, ThemeChoice::Light] {
                    app.state.set_mode(mode);
                    app.state.theme = theme;
                    app.state.panels.build_drawer_open = true;
                    for _ in 0..2 {
                        let raw = egui::RawInput {
                            screen_rect: Some(egui::Rect::from_min_size(
                                egui::Pos2::ZERO,
                                egui::vec2(w, h),
                            )),
                            ..Default::default()
                        };
                        let _ = ctx.run(raw, |ctx| app.frame(ctx));
                    }
                }
            }
        }
    }

    #[test]
    fn program_drawer_serial_tabs_render_with_data() {
        use crate::ui::program::DrawerTab;
        let ctx = egui::Context::default();
        let mut app = App::for_test();
        app.state.set_mode(Mode::Program);
        app.state.panels.program_drawer_open = true;
        let mut bytes = Vec::new();
        for i in 0..5000u64 {
            for b in format!("a:{},b:{},c:{},d:{}\n", i % 90, i % 7, -(i as i64), i * 2).bytes() {
                bytes.push(crate::emulator::TxByte {
                    usart: 0,
                    byte: b,
                    cycle: i * 1000,
                });
            }
        }
        app.serial_log.extend(&bytes);
        for tab in [DrawerTab::SerialMonitor, DrawerTab::SerialPlotter] {
            app.state.program_ui.drawer = tab;
            for (w, h) in [(1280.0, 800.0), (700.0, 380.0), (0.0, 0.0)] {
                let raw = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(w, h),
                    )),
                    ..Default::default()
                };
                let _ = ctx.run(raw, |ctx| app.frame(ctx));
            }
        }
    }
}
