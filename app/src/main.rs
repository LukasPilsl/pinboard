//! Pinboard desktop app (GPL-3.0-only).
mod app;
mod controller;
mod emulator;
mod placement;
mod program;
mod project;
mod quickstart;
mod settings;
mod state;
mod toolchain;
mod ui;
mod view;

fn main() -> eframe::Result {
    eframe::run_native(
        "Pinboard",
        eframe::NativeOptions::default(),
        Box::new(|_cc| Ok(Box::new(app::App::new()))),
    )
}
