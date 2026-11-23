//! Serializable project-ish state shared by the UI panels.
use crate::program::ProgramView;
use crate::project::Project;
use crate::ui::canvas::CanvasState;
use crate::ui::palette::Editor;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Recently loaded hex files kept in `AppState::recent_files`.
pub const RECENT_MAX: usize = 8;

/// Boards offered in the selector: (directory name under `boards/`, label).
pub const BOARDS: [(&str, &str); 2] = [("uno", "Arduino Uno"), ("mega2560", "Arduino Mega 2560")];

pub const MIN_SPEED: f32 = 0.1;
/// Speeds at or above this run as fast as possible.
pub const MAX_SPEED: f32 = 100.0;

/// Top-level mode: the circuit canvas or the Arduino IDE style programming environment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Mode {
    #[default]
    Build,
    Program,
}

impl Mode {
    pub const ALL: [Mode; 2] = [Mode::Build, Mode::Program];
    pub fn label(self) -> &'static str {
        match self {
            Mode::Build => "Build",
            Mode::Program => "Program",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ThemeChoice {
    #[default]
    Dark,
    Light,
}

impl ThemeChoice {
    pub fn toggled(self) -> Self {
        match self {
            ThemeChoice::Dark => ThemeChoice::Light,
            ThemeChoice::Light => ThemeChoice::Dark,
        }
    }
}

pub const PANEL_MIN_W: f32 = 180.0;
pub const PANEL_MAX_W: f32 = 520.0;
pub const DRAWER_MIN_H: f32 = 90.0;
pub const DRAWER_MAX_H: f32 = 700.0;

/// Panel sizes and visibility, remembered across launches.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PanelPrefs {
    /// Build mode: component palette width / visibility.
    pub palette_width: f32,
    pub palette_open: bool,
    /// Program mode: sketch side panel width / visibility.
    pub side_width: f32,
    pub side_open: bool,
    /// Bottom drawers (Build: serial monitor; Program: Output/Problems/Serial tabs).
    pub build_drawer_height: f32,
    pub build_drawer_open: bool,
    pub program_drawer_height: f32,
    pub program_drawer_open: bool,
    /// Program mode: last selected drawer tab (Output, Problems, Serial ...).
    pub program_drawer_tab: crate::ui::program::DrawerTab,
}

impl Default for PanelPrefs {
    fn default() -> Self {
        PanelPrefs {
            palette_width: 260.0,
            palette_open: true,
            side_width: 240.0,
            side_open: true,
            build_drawer_height: 160.0,
            build_drawer_open: false,
            program_drawer_height: 200.0,
            program_drawer_open: true,
            program_drawer_tab: Default::default(),
        }
    }
}

impl PanelPrefs {
    /// Replace NaN/out-of-range sizes (hand-edited or corrupt settings) with sane ones.
    pub fn sanitized(mut self) -> Self {
        let fix = |v: f32, lo: f32, hi: f32, d: f32| {
            if v.is_finite() {
                v.clamp(lo, hi)
            } else {
                d
            }
        };
        let d = PanelPrefs::default();
        self.palette_width = fix(
            self.palette_width,
            PANEL_MIN_W,
            PANEL_MAX_W,
            d.palette_width,
        );
        self.side_width = fix(self.side_width, PANEL_MIN_W, PANEL_MAX_W, d.side_width);
        self.build_drawer_height = fix(
            self.build_drawer_height,
            DRAWER_MIN_H,
            DRAWER_MAX_H,
            d.build_drawer_height,
        );
        self.program_drawer_height = fix(
            self.program_drawer_height,
            DRAWER_MIN_H,
            DRAWER_MAX_H,
            d.program_drawer_height,
        );
        self
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppState {
    /// Build or Program; switching never touches the emulator or the canvas.
    pub mode: Mode,
    pub theme: ThemeChoice,
    pub panels: PanelPrefs,
    /// Program mode UI state (open example, drawer tab); not saved.
    #[serde(skip)]
    pub program_ui: crate::ui::program::ProgramUi,
    /// Transient message (bottom right); not saved.
    #[serde(skip)]
    pub toast: Option<crate::ui::shell::Toast>,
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
    /// Palette, selection, tools, undo history, file dialog; not saved.
    #[serde(skip)]
    pub editor: Editor,
    /// Last hex-file read error, shown in the status bar; cleared on a successful load.
    #[serde(skip)]
    pub load_error: Option<String>,
    /// Neutral (non-error) status bar hint.
    pub status_hint: Option<String>,
    /// Compatibility warning for the last load (e.g. program too big for the board). Loads
    /// still go ahead; the status bar shows this in orange.
    #[serde(skip)]
    pub load_warning: Option<String>,
    /// Most recent first, unique, at most `RECENT_MAX`.
    pub recent_files: Vec<String>,
    /// Analysis of the last loaded hex (code panel); not saved.
    #[serde(skip)]
    pub program: Option<ProgramView>,
    /// Why the project does not build into a circuit (status bar); not saved.
    #[serde(skip)]
    pub build_error: Option<String>,
    /// Last project file opened or saved and last hex loaded; remembered across launches.
    #[serde(skip)]
    pub last_project: Option<String>,
    #[serde(skip)]
    pub last_hex: Option<String>,
    /// Problem writing the settings file (status bar); not saved.
    #[serde(skip)]
    pub settings_error: Option<String>,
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
    /// Baud picked in the Program monitor; None follows the sketch.
    pub baud_pick: Option<u32>,
    /// Serial Plotter: points shown (100/500/1000/2000).
    pub plot_window: usize,
    /// Plotter x axis: simulated time instead of sample index.
    pub plot_time_x: bool,
    pub plot_autoscale: bool,
    pub plot_y_min: f64,
    pub plot_y_max: f64,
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
            baud_pick: None,
            plot_window: 500,
            plot_time_x: false,
            plot_autoscale: true,
            plot_y_min: 0.0,
            plot_y_max: 1023.0,
            input: String::new(),
        }
    }
}

impl Default for AppState {
    fn default() -> Self {
        AppState {
            mode: Mode::default(),
            theme: ThemeChoice::default(),
            panels: PanelPrefs::default(),
            program_ui: Default::default(),
            toast: None,
            board: "uno".into(),
            hex_path: String::new(),
            running: false,
            speed: 1.0,
            serial: SerialSettings::default(),
            project: Project::default(),
            canvas: CanvasState::default(),
            editor: Editor::default(),
            load_error: None,
            status_hint: None,
            load_warning: None,
            recent_files: Vec::new(),
            program: None,
            build_error: None,
            last_project: None,
            last_hex: None,
            settings_error: None,
        }
    }
}

impl AppState {
    /// Switch mode. Pure state change: the emulator thread and canvas state are untouched.
    pub fn set_mode(&mut self, mode: Mode) {
        self.mode = mode;
    }
}

/// Move `path` to the front of `list` (dropping an older copy) and cap the list at `RECENT_MAX`.
/// Blank paths are ignored.
pub fn push_recent(list: &mut Vec<String>, path: &str) {
    let path = path.trim();
    if path.is_empty() {
        return;
    }
    list.retain(|p| p != path);
    list.insert(0, path.to_string());
    list.truncate(RECENT_MAX);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mode_switch_keeps_running_and_canvas_state() {
        let mut st = AppState {
            running: true,
            speed: 4.0,
            ..AppState::default()
        };
        st.set_mode(Mode::Program);
        assert_eq!(st.mode, Mode::Program);
        st.set_mode(Mode::Build);
        assert_eq!(st.mode, Mode::Build);
        assert!(st.running && st.speed == 4.0);
    }

    #[test]
    fn panel_prefs_sanitized() {
        let p = PanelPrefs {
            palette_width: f32::NAN,
            side_width: 1e9,
            build_drawer_height: -5.0,
            ..PanelPrefs::default()
        }
        .sanitized();
        assert_eq!(p.palette_width, PanelPrefs::default().palette_width);
        assert_eq!(p.side_width, PANEL_MAX_W);
        assert_eq!(p.build_drawer_height, DRAWER_MIN_H);
    }

    #[test]
    fn recent_files_dedupe_and_cap() {
        let mut list = Vec::new();
        for i in 0..12 {
            push_recent(&mut list, &format!("f{i}.hex"));
        }
        assert_eq!(list.len(), RECENT_MAX);
        assert_eq!(list[0], "f11.hex");
        assert_eq!(list[RECENT_MAX - 1], "f4.hex");
        push_recent(&mut list, "f6.hex");
        assert_eq!(list.len(), RECENT_MAX);
        assert_eq!(list[0], "f6.hex");
        assert_eq!(list.iter().filter(|p| *p == "f6.hex").count(), 1);
        push_recent(&mut list, "  ");
        push_recent(&mut list, "");
        assert_eq!(list.len(), RECENT_MAX);
    }
}
