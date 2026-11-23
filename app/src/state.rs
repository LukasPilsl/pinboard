//! Serializable project-ish state shared by the UI panels.
use crate::project::Project;
use crate::ui::canvas::CanvasState;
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
    /// Serial monitor settings.
    pub serial: SerialSettings,
    /// Canvas contents (board, breadboard, wires).
    pub project: Project,
    /// Pan/zoom and hover, not saved.
    #[serde(skip)]
    pub canvas: CanvasState,
    /// Last hex-file read error, shown in the status bar; cleared on a successful load.
    #[serde(skip)]
    pub load_error: Option<String>,
}

/// What a line ending adds to text the user sends to the board (Arduino IDE's options).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum LineEnding {
    None,
    #[default]
    Newline,
    CarriageReturn,
    Both,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct SerialSettings {
    /// Selected USART (0 on the Uno; 0..=3 on the Mega 2560).
    pub usart: usize,
    pub line_ending: LineEnding,
    pub auto_scroll: bool,
    pub timestamps: bool,
    pub hex: bool,
    /// Text being typed for the next send; not saved.
    #[serde(skip)]
    pub input: String,
}

impl Default for SerialSettings {
    fn default() -> Self {
        SerialSettings {
            usart: 0,
            line_ending: LineEnding::default(),
            auto_scroll: true,
            timestamps: false,
            hex: false,
            input: String::new(),
        }
    }
}

impl Default for AppState {
    fn default() -> Self {
        AppState {
            board: "uno".into(),
            hex_path: String::new(),
            running: false,
            speed: 1.0,
            serial: SerialSettings::default(),
            project: Project::default(),
            canvas: CanvasState::default(),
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
