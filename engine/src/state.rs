//! Serializable project-ish state shared by the UI panels.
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

/// Program-mode bottom drawer tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum DrawerTab {
    #[default]
    Output,
    Problems,
    SerialMonitor,
    SerialPlotter,
}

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
    pub program_drawer_tab: DrawerTab,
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
    if let Some(d) = std::env::current_exe()
        .ok()
        .and_then(|e| data_dir_for_exe(&e))
    {
        return d;
    }
    PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/.."))
}

/// First ancestor of `exe` that contains `boards/`, skipping Cargo target directories: tauri-build
/// copies the bundled resources next to the dev binary (`target/<profile>`), and that partial copy
/// must not shadow the repository root. A target dir is recognised by the `CACHEDIR.TAG` file
/// cargo writes in it (so a repo under a directory named `target` or a custom `CARGO_TARGET_DIR`
/// both work), checked on the candidate and its two parents.
fn data_dir_for_exe(exe: &std::path::Path) -> Option<PathBuf> {
    exe.ancestors().skip(1).find_map(|a| {
        let in_target = a
            .ancestors()
            .take(3)
            .any(|p| p.join("CACHEDIR.TAG").is_file());
        (!in_target && a.join("boards").is_dir()).then(|| a.to_path_buf())
    })
}

pub fn board_toml(data: &std::path::Path, board: &str) -> PathBuf {
    data.join("boards").join(board).join("board.toml")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Fresh scratch dir under the system temp dir.
    fn scratch(name: &str) -> PathBuf {
        let d =
            std::env::temp_dir().join(format!("pinboard-datadir-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn mk(p: &std::path::Path) {
        std::fs::create_dir_all(p).unwrap();
    }

    fn tag(p: &std::path::Path) {
        mk(p);
        std::fs::write(
            p.join("CACHEDIR.TAG"),
            "Signature: 8a477f597d28d172789f06886806bc55\n",
        )
        .unwrap();
    }

    #[test]
    fn data_dir_repo_root() {
        let r = scratch("repo");
        mk(&r.join("boards"));
        tag(&r.join("target"));
        mk(&r.join("target/debug/boards")); // tauri-build's partial copy
        let exe = r.join("target/debug/pinboard-desktop");
        assert_eq!(data_dir_for_exe(&exe), Some(r.clone()));
        let _ = std::fs::remove_dir_all(r);
    }

    #[test]
    fn data_dir_repo_under_dir_named_target() {
        let base = scratch("named");
        let r = base.join("target/checkout");
        mk(&r.join("boards"));
        tag(&r.join("target"));
        mk(&r.join("target/release/boards"));
        let exe = r.join("target/release/pinboard-desktop");
        assert_eq!(data_dir_for_exe(&exe), Some(r.clone()));
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn data_dir_installed_bundle_inside_target() {
        let t = scratch("bundle");
        tag(&t);
        let res = t.join("Pinboard.app/Contents/Resources");
        mk(&res.join("boards"));
        let exe = res.join("Pinboard"); // exe next to boards, as in the Linux layout
        assert_eq!(data_dir_for_exe(&exe), Some(res));
        let _ = std::fs::remove_dir_all(t);
    }

    #[test]
    fn data_dir_custom_cargo_target_dir() {
        let r = scratch("custom");
        mk(&r.join("boards"));
        let t = r.join("elsewhere/build-out");
        tag(&t);
        mk(&t.join("debug/boards"));
        let exe = t.join("debug/pinboard-desktop");
        assert_eq!(data_dir_for_exe(&exe), Some(r.clone()));
        let _ = std::fs::remove_dir_all(r);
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
