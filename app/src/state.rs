//! Serializable project-ish state shared by the UI panels.
use crate::program::ProgramView;
use crate::project::Project;
use crate::ui::canvas::CanvasState;
use crate::ui::palette::Editor;
pub use pinboard_engine::state::*;
use serde::{Deserialize, Serialize};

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
}
