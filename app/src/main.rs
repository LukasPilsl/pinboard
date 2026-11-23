//! Pinboard desktop app (GPL-3.0-only).
mod app;
mod emulator;
mod state;
mod ui;

fn main() -> eframe::Result {
    eframe::run_native(
        "Pinboard",
        eframe::NativeOptions::default(),
        Box::new(|_cc| Ok(Box::new(app::App::new()))),
    )
}
