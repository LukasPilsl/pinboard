//! UI panels. Each panel lives in its own file and exposes one `show(ui, cx)` function, so
//! parallel workers only touch their own file. Register new panels in `app.rs::update`.
pub mod board_art;
pub mod canvas;
pub mod code;
pub mod icons;
pub mod palette;
pub mod panels;
pub mod program;
pub mod serial;
pub mod shell;
pub mod status;
pub mod theme;
pub mod toolbar;

use crate::emulator::{EmulatorHandle, Snapshot};
use crate::state::AppState;
use serial::SerialLog;
use std::path::Path;

/// Everything a panel may read or change for one frame.
pub struct UiCtx<'a> {
    pub state: &'a mut AppState,
    pub emu: &'a EmulatorHandle,
    /// Latest emulator snapshot (never blocks).
    pub snap: &'a Snapshot,
    pub data_dir: &'a Path,
    /// Accumulated serial output, owned by `App`.
    pub serial_log: &'a mut SerialLog,
}
