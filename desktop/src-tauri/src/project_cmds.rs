//! Project commands: create/open/save/rename, recent list, sources, schematic, native dialogs.
use crate::state::Backend;
use pinboard_engine::emulator::Command;
use pinboard_engine::project::Project;
use pinboard_engine::projectfolder::{ProjectFolder, PROJECT_EXT};
use serde::Serialize;
use std::path::Path;
use tauri::{AppHandle, Emitter, State};
use tauri_plugin_dialog::DialogExt;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ProjectInfo {
    /// Absolute path of the `.pinboard` file.
    pub path: String,
    pub dir: String,
    pub name: String,
    pub description: String,
    pub controller: String,
    pub speed: f64,
    pub program_mode_enabled: Option<bool>,
    pub program_owns_board: bool,
}

fn info(f: &ProjectFolder) -> ProjectInfo {
    let flag = f.meta.program_mode_enabled;
    ProjectInfo {
        path: f.file().to_string_lossy().into_owned(),
        dir: f.dir().to_string_lossy().into_owned(),
        name: f.meta.name.clone(),
        description: f.meta.description.clone(),
        controller: f.meta.controller.clone(),
        speed: f.meta.simulation.speed,
        program_mode_enabled: flag,
        program_owns_board: flag.unwrap_or(false),
    }
}

fn err<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

impl Backend {
    fn read_recent(&self) -> Vec<String> {
        std::fs::read_to_string(&self.recent_file)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    fn write_recent(&self, recent: &[String]) {
        if let Some(parent) = self.recent_file.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(
            &self.recent_file,
            serde_json::to_string(recent).unwrap_or_default(),
        );
    }

    fn adopt(&self, f: ProjectFolder) -> Result<ProjectInfo, String> {
        let (sch, _warn) = f.load_schematic().map_err(err)?;
        let mut recent = self.read_recent();
        f.push_recent(&mut recent);
        self.write_recent(&recent);
        let mut g = self.lock();
        // Opening or creating a project replaces the run: stop the old simulation and reset
        // the run-related state so the new project starts paused with clean activity LEDs.
        g.controller.emu.send(Command::Stop);
        g.controller.emu.send(Command::Reset);
        g.tx_until = None;
        g.rx_until = None;
        g.last_emit = None;
        g.speed = f.meta.simulation.speed;
        g.controller.sync_circuit(&sch, &self.lib);
        let i = info(&f);
        g.schematic = Some(sch);
        g.folder = Some(f);
        g.scratch_board = None;
        drop(g);
        self.serial_sync();
        Ok(i)
    }

    pub fn project_create(
        &self,
        parent: &str,
        name: &str,
        description: &str,
        controller: &str,
    ) -> Result<ProjectInfo, String> {
        let f =
            ProjectFolder::create(Path::new(parent), name, description, controller).map_err(err)?;
        self.adopt(f)
    }

    pub fn project_open(&self, path: &str) -> Result<ProjectInfo, String> {
        let f = ProjectFolder::open(Path::new(path)).map_err(err)?;
        self.adopt(f)
    }

    fn with_folder<T>(
        &self,
        f: impl FnOnce(&mut ProjectFolder, &mut Option<Project>) -> Result<T, String>,
    ) -> Result<T, String> {
        let mut g = self.lock();
        let g = &mut *g;
        let folder = g.folder.as_mut().ok_or("no project open")?;
        f(folder, &mut g.schematic)
    }

    /// Writes metadata (including the current simulation speed) and the schematic.
    pub fn project_save(&self) -> Result<ProjectInfo, String> {
        let speed = self.lock().speed;
        self.with_folder(|f, sch| {
            f.meta.simulation.speed = speed;
            f.save().map_err(err)?;
            if let Some(s) = sch {
                f.save_schematic(s).map_err(err)?;
            }
            Ok(info(f))
        })
    }

    pub fn project_rename(&self, new_name: &str) -> Result<ProjectInfo, String> {
        let i = self.with_folder(|f, _| {
            f.rename(new_name).map_err(err)?;
            Ok(info(f))
        })?;
        let mut recent = self.read_recent();
        recent.retain(|p| Path::new(p).exists());
        if let Some(f) = self.lock().folder.as_ref() {
            f.push_recent(&mut recent);
        }
        self.write_recent(&recent);
        Ok(i)
    }

    /// Recent `.pinboard` paths, most recent first; entries that no longer exist are dropped.
    pub fn project_recent(&self) -> Vec<String> {
        self.read_recent()
            .into_iter()
            .filter(|p| Path::new(p).exists())
            .collect()
    }

    pub fn project_current(&self) -> Option<ProjectInfo> {
        self.lock().folder.as_ref().map(info)
    }

    /// Returns and clears the pending OS-open failure, if any.
    pub fn take_startup_error(&self) -> Option<String> {
        self.lock().startup_error.take()
    }

    pub fn project_list_sources(&self) -> Result<Vec<String>, String> {
        self.with_folder(|f, _| Ok(f.list_sources().into_iter().map(|s| s.path).collect()))
    }

    pub fn source_read(&self, rel: &str) -> Result<String, String> {
        self.with_folder(|f, _| f.read_source(rel).map_err(err))
    }

    pub fn source_write(&self, rel: &str, text: &str) -> Result<(), String> {
        self.with_folder(|f, _| f.write_source(rel, text).map_err(err))
    }

    pub fn schematic_load(&self) -> Result<serde_json::Value, String> {
        self.with_folder(|f, sch| {
            let (p, _) = f.load_schematic().map_err(err)?;
            let v = serde_json::to_value(&p).map_err(err)?;
            *sch = Some(p);
            Ok(v)
        })
    }

    /// Validates, stores and saves the schematic, and pushes it to the simulator.
    pub fn schematic_save(&self, v: serde_json::Value) -> Result<(), String> {
        let p: Project = serde_json::from_value(v).map_err(err)?;
        self.with_folder(|f, sch| {
            f.save_schematic(&p).map_err(err)?;
            *sch = Some(p);
            Ok(())
        })?;
        self.sync_schematic()
    }

    /// Stores the schematic in memory (no disk write) and pushes it to the simulator.
    pub fn sim_apply_schematic(&self, v: serde_json::Value) -> Result<(), String> {
        let p: Project = serde_json::from_value(v).map_err(err)?;
        self.lock().schematic = Some(p);
        self.sync_schematic()
    }

    fn sync_schematic(&self) -> Result<(), String> {
        let mut g = self.lock();
        let g = &mut *g;
        if let Some(p) = g.schematic.as_ref() {
            g.controller.sync_circuit(p, &self.lib);
        }
        match &g.controller.build_error {
            Some(e) => Err(e.clone()),
            None => Ok(()),
        }
    }

    /// `None` clears the override (back to the default, IDE path).
    pub fn set_program_mode_enabled(&self, v: Option<bool>) -> Result<ProjectInfo, String> {
        let r = self.with_folder(|f, _| {
            f.meta.program_mode_enabled = v;
            f.save().map_err(err)?;
            Ok(info(f))
        });
        self.serial_sync();
        r
    }
}

#[tauri::command]
pub fn project_create(
    b: State<Backend>,
    parent: String,
    name: String,
    description: String,
    controller: String,
) -> Result<ProjectInfo, String> {
    b.project_create(&parent, &name, &description, &controller)
}

#[tauri::command]
pub fn project_open(b: State<Backend>, path: String) -> Result<ProjectInfo, String> {
    b.project_open(&path)
}

#[tauri::command]
pub fn project_save(b: State<Backend>) -> Result<ProjectInfo, String> {
    b.project_save()
}

#[tauri::command]
pub fn project_rename(b: State<Backend>, new_name: String) -> Result<ProjectInfo, String> {
    b.project_rename(&new_name)
}

#[tauri::command]
pub fn project_recent(b: State<Backend>) -> Vec<String> {
    b.project_recent()
}

#[tauri::command]
pub fn project_current(b: State<Backend>) -> Option<ProjectInfo> {
    b.project_current()
}

#[tauri::command]
pub fn take_startup_error(b: State<Backend>) -> Option<String> {
    b.take_startup_error()
}

#[tauri::command]
pub fn project_list_sources(b: State<Backend>) -> Result<Vec<String>, String> {
    b.project_list_sources()
}

#[tauri::command]
pub fn source_read(b: State<Backend>, path: String) -> Result<String, String> {
    b.source_read(&path)
}

#[tauri::command]
pub fn source_write(b: State<Backend>, path: String, text: String) -> Result<(), String> {
    b.source_write(&path, &text)
}

#[tauri::command]
pub fn schematic_load(b: State<Backend>) -> Result<serde_json::Value, String> {
    b.schematic_load()
}

#[tauri::command]
pub fn schematic_save(b: State<Backend>, schematic: serde_json::Value) -> Result<(), String> {
    b.schematic_save(schematic)
}

#[tauri::command]
pub fn set_program_mode_enabled(
    b: State<Backend>,
    enabled: Option<bool>,
) -> Result<ProjectInfo, String> {
    b.set_program_mode_enabled(enabled)
}

#[tauri::command]
pub fn program_owns_board(b: State<Backend>) -> bool {
    b.program_owns_board()
}

/// Native folder picker; `None` when cancelled.
#[tauri::command]
pub async fn dialog_pick_folder(app: AppHandle) -> Option<String> {
    app.dialog()
        .file()
        .blocking_pick_folder()
        .and_then(|p| p.into_path().ok())
        .map(|p| p.to_string_lossy().into_owned())
}

/// Native picker for a `.pinboard` file; `None` when cancelled.
#[tauri::command]
pub async fn dialog_pick_project(app: AppHandle) -> Option<String> {
    app.dialog()
        .file()
        .add_filter("Pinboard project", &[PROJECT_EXT])
        .blocking_pick_file()
        .and_then(|p| p.into_path().ok())
        .map(|p| p.to_string_lossy().into_owned())
}

/// Native picker for an Intel HEX file; `None` when cancelled.
#[tauri::command]
pub async fn dialog_pick_hex(app: AppHandle) -> Option<String> {
    app.dialog()
        .file()
        .add_filter("Intel HEX", &["hex"])
        .blocking_pick_file()
        .and_then(|p| p.into_path().ok())
        .map(|p| p.to_string_lossy().into_owned())
}

/// Opens a project handed over by the OS (double-click, CLI argument) and emits `project-opened`
/// or `project-open-failed`. A failure is also kept in the backend until the UI takes it, so a
/// cold-start event emitted before the UI listens is not lost.
pub fn open_external(app: &AppHandle, b: &Backend, path: &str) {
    match b.project_open(path) {
        Ok(i) => {
            let _ = app.emit("project-opened", i);
        }
        Err(e) => {
            b.lock().startup_error = Some(e.clone());
            let _ = app.emit("project-open-failed", e);
        }
    }
}

/// First command-line argument (after the program name) that names a `.pinboard` file.
pub fn project_arg(args: impl IntoIterator<Item = String>) -> Option<String> {
    args.into_iter().skip(1).find(|a| {
        Path::new(a)
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case(PROJECT_EXT))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn backend(tmp: &Path) -> Backend {
        Backend::new(
            pinboard_engine::state::data_dir(),
            tmp.join("cfg").join("recent.json"),
        )
        .unwrap()
    }

    #[test]
    fn create_open_save_rename_roundtrip() {
        let t = tempfile::tempdir().unwrap();
        let b = backend(t.path());
        let parent = t.path().join("proj");
        let i = b
            .project_create(parent.to_str().unwrap(), "Blinky", "demo", "uno")
            .unwrap();
        assert_eq!(i.name, "Blinky");
        assert!(Path::new(&i.path).is_file());
        assert!(!b.program_owns_board());
        assert!(
            b.set_program_mode_enabled(Some(true))
                .unwrap()
                .program_owns_board
        );
        b.source_write("Blinky.ino", "void setup(){}\nvoid loop(){}\n")
            .unwrap();
        assert!(b
            .project_list_sources()
            .unwrap()
            .iter()
            .any(|s| s == "Blinky.ino"));
        let sch = b.schematic_load().unwrap();
        b.schematic_save(sch).unwrap();
        b.sim_set_speed(2.0).unwrap();
        b.project_save().unwrap();
        let r = b.project_rename("Renamed").unwrap();
        assert_eq!(r.name, "Renamed");
        assert!(r.path.ends_with("Renamed.pinboard"), "{}", r.path);

        let b2 = backend(t.path());
        let o = b2.project_open(&r.path).unwrap();
        assert_eq!(o.name, "Renamed");
        assert_eq!(o.description, "demo");
        assert_eq!(o.speed, 2.0);
        assert_eq!(o.program_mode_enabled, Some(true));
        assert!(b2.program_owns_board());
        assert_eq!(
            b2.source_read("Renamed.ino").unwrap(), // the main sketch follows the rename
            "void setup(){}\nvoid loop(){}\n"
        );
        assert_eq!(b2.project_recent(), vec![r.path.clone()]);
        assert!(b2.source_read("../x").is_err());
        let c = b2.set_program_mode_enabled(None).unwrap();
        assert!(!c.program_owns_board);
    }

    #[test]
    fn opening_another_project_stops_simulation() {
        use std::time::{Duration, Instant};
        let t = tempfile::tempdir().unwrap();
        let b = backend(t.path());
        let a = t.path().join("a");
        let c = t.path().join("c");
        b.project_create(a.to_str().unwrap(), "A", "", "uno")
            .unwrap();
        let hex = b.data_dir.join("firmware/out/blink_uno.hex");
        b.sim_load_hex(hex.to_str().unwrap(), Some("uno")).unwrap();
        b.sim_set_speed(10.0).unwrap();
        b.sim_run();
        let wait_running = |want: bool| {
            let start = Instant::now();
            while b.lock().controller.emu.snapshot().running != want {
                assert!(
                    start.elapsed() < Duration::from_secs(8),
                    "running != {want}"
                );
                std::thread::sleep(Duration::from_millis(5));
            }
        };
        wait_running(true);
        b.project_create(c.to_str().unwrap(), "C", "", "uno")
            .unwrap();
        wait_running(false);
        assert!(b.lock().tx_until.is_none() && b.lock().rx_until.is_none());
    }

    #[test]
    fn startup_error_is_taken_once() {
        let t = tempfile::tempdir().unwrap();
        let b = backend(t.path());
        assert_eq!(b.take_startup_error(), None);
        b.lock().startup_error = Some("bad file".into());
        assert_eq!(b.take_startup_error().as_deref(), Some("bad file"));
        assert_eq!(b.take_startup_error(), None);
    }

    #[test]
    fn errors_without_project() {
        let t = tempfile::tempdir().unwrap();
        let b = backend(t.path());
        assert!(b.project_save().is_err());
        assert!(b.project_open("/nope").is_err());
        assert!(b.project_recent().is_empty());
    }

    #[test]
    fn project_arg_picks_pinboard() {
        let a = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(
            project_arg(a(&["app", "/x/A.pinboard"])),
            Some("/x/A.pinboard".into())
        );
        assert_eq!(project_arg(a(&["a.pinboard"])), None);
        assert_eq!(project_arg(a(&["app", "--x"])), None);
    }
}
