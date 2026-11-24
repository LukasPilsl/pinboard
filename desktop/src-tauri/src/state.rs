//! Backend state owned by Tauri (`app.manage(Backend)`). All logic lives in plain methods so
//! tests need no window; `project_cmds.rs` / `sim_cmds.rs` are thin command wrappers.
use pinboard_core::circuit::component_loader::ComponentLibrary;
use pinboard_engine::controller::Controller;
use pinboard_engine::project::Project;
use pinboard_engine::projectfolder::ProjectFolder;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// Simulation speed bounds accepted by `sim_set_speed` (multiplier of real time).
pub const SPEED_MIN: f64 = 0.01;
pub const SPEED_MAX: f64 = 10.0;
/// Snapshot event interval (~30 Hz).
pub const SNAPSHOT_INTERVAL: Duration = Duration::from_millis(33);
/// How long the TX/RX board LEDs stay lit after serial activity.
pub const ACTIVITY_HOLD: Duration = Duration::from_millis(50);

pub(crate) struct Inner {
    pub folder: Option<ProjectFolder>,
    pub schematic: Option<Project>,
    pub controller: Controller,
    pub speed: f64,
    pub last_emit: Option<Instant>,
    pub tx_until: Option<Instant>,
    pub rx_until: Option<Instant>,
    /// Failure of an OS-handed project open (double-click / CLI argument) that happened
    /// before the UI registered its listeners. Taken once by `take_startup_error`.
    pub startup_error: Option<String>,
    /// Feed of USART0 output to the virtual serial port thread (when exposed).
    pub port_tx: Option<std::sync::mpsc::Sender<Vec<u8>>>,
    /// Board of the unsaved scratch project (start-screen card); `None` when none or a saved
    /// project is open. Lets the virtual port be exposed before the first save.
    pub scratch_board: Option<String>,
}

pub struct Backend {
    pub(crate) data_dir: PathBuf,
    pub(crate) recent_file: PathBuf,
    pub(crate) lib: ComponentLibrary,
    // Declared before `inner`: the port thread holds an emulator Sender clone, so it must be
    // joined before the emulator handle (dropped with `inner`) waits for its channel to close.
    pub(crate) serial: Mutex<crate::serial_ports::SerialState>,
    pub(crate) serial_board: crate::serial_ports::BoardSlot,
    pub(crate) inner: Mutex<Inner>,
}

impl Backend {
    /// `data_dir` holds `boards/`, `components/`, `firmware/`; `recent_file` stores recent projects.
    pub fn new(data_dir: PathBuf, recent_file: PathBuf) -> Result<Backend, String> {
        let lib = ComponentLibrary::scan(data_dir.join("components"))
            .map_err(|e| format!("component library: {e:?}"))?;
        Ok(Backend {
            data_dir,
            recent_file,
            lib,
            serial: Mutex::new(crate::serial_ports::SerialState::new()),
            serial_board: Mutex::new(None),
            inner: Mutex::new(Inner {
                folder: None,
                schematic: None,
                controller: Controller::new(),
                speed: 1.0,
                last_emit: None,
                tx_until: None,
                rx_until: None,
                startup_error: None,
                port_tx: None,
                scratch_board: None,
            }),
        })
    }

    /// Default location: engine `data_dir()`, recent list next to the app settings file.
    pub fn with_defaults() -> Result<Backend, String> {
        let data = pinboard_engine::state::data_dir();
        let recent = pinboard_engine::settings::settings_path()
            .map(|p| p.with_file_name("recent_projects.json"))
            .unwrap_or_else(|| data.join("recent_projects.json"));
        Backend::new(data, recent)
    }

    pub(crate) fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// True when Pinboard's internal programming (not the Arduino IDE virtual port) owns the
    /// board for the open project. Only the stored flag; unset means the IDE path (false).
    pub fn program_owns_board(&self) -> bool {
        self.lock()
            .folder
            .as_ref()
            .and_then(|f| f.meta.program_mode_enabled)
            .unwrap_or(false)
    }
}
