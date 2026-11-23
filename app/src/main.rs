//! Pinboard desktop app (GPL-3.0-only).
mod app;
mod state;
pub use pinboard_engine::{
    controller, emulator, placement, program, project, quickstart, settings, toolchain, view,
};
mod ui;

fn main() -> eframe::Result {
    eframe::run_native(
        "Pinboard",
        eframe::NativeOptions::default(),
        Box::new(|_cc| Ok(Box::new(app::App::new()))),
    )
}
