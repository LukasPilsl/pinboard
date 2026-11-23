//! Serializable project-ish state shared by the UI panels.
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Boards offered in the selector: (directory name under `boards/`, label).
pub const BOARDS: [(&str, &str); 2] = [("uno", "Arduino Uno"), ("mega2560", "Arduino Mega 2560")];

pub const MIN_SPEED: f32 = 0.1;
/// Speeds at or above this run as fast as possible.
pub const MAX_SPEED: f32 = 100.0;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppState {
    /// Directory name under `boards/`.
    pub board: String,
    pub hex_path: String,
    pub running: bool,
    pub speed: f32,
    /// Last hex-file read error, shown in the status bar; cleared on a successful load.
    #[serde(skip)]
    pub load_error: Option<String>,
}

impl Default for AppState {
    fn default() -> Self {
        AppState {
            board: "uno".into(),
            hex_path: String::new(),
            running: false,
            speed: 1.0,
            load_error: None,
        }
    }
}

/// Locate the data root (the directory containing `boards/`):
/// `PINBOARD_DATA_DIR`, else the executable's ancestors, else the repo root.
pub fn data_dir() -> PathBuf {
    if let Some(d) = std::env::var_os("PINBOARD_DATA_DIR") {
        return PathBuf::from(d);
    }
    if let Ok(exe) = std::env::current_exe() {
        for a in exe.ancestors().skip(1) {
            if a.join("boards").is_dir() {
                return a.to_path_buf();
            }
        }
    }
    PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/.."))
}

pub fn board_toml(data: &std::path::Path, board: &str) -> PathBuf {
    data.join("boards").join(board).join("board.toml")
}
