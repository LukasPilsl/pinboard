//! Program mode build commands: wraps `engine::toolchain` (arduino-cli). Compiling runs on a
//! background thread and streams `compile-event`s; upload = compile, then load the hex into the
//! simulator. Both are refused unless the project enabled programming (`program_mode_enabled`).
use crate::state::Backend;
use pinboard_engine::emulator::Command;
use pinboard_engine::toolchain::compile::{
    compile, CompileError, CompileEvent, CompileJob, SketchSource, Stream,
};
use pinboard_engine::toolchain::diagnostics::{Diagnostic, Severity};
use pinboard_engine::toolchain::{locate, CORE_AVR, FQBN_MEGA2560, FQBN_UNO};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{AppHandle, Emitter, Manager, State};

pub const CORE_INSTALL_CMD: &str = "arduino-cli core install arduino:avr";
static BUILDING: AtomicBool = AtomicBool::new(false);

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct DiagDto {
    pub severity: &'static str,
    pub file: Option<String>,
    pub line: Option<u32>,
    pub col: Option<u32>,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct SizeDto {
    pub program_bytes: u64,
    pub max_program_bytes: u64,
    pub data_bytes: u64,
    pub max_data_bytes: u64,
}

/// `kind`: `started` | `line` | `finished`. Setup problems arrive as `finished` with `setup`.
#[derive(Debug, Clone, Serialize, PartialEq, Default)]
pub struct CompileEventDto {
    pub kind: &'static str,
    pub upload: bool,
    pub stream: Option<&'static str>,
    pub text: Option<String>,
    pub ok: Option<bool>,
    pub error: Option<String>,
    /// `cli_missing` | `core_missing`
    pub setup: Option<&'static str>,
    pub diagnostics: Vec<DiagDto>,
    pub size: Option<SizeDto>,
    pub uploaded: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ToolchainStatus {
    pub cli_found: bool,
    pub cli_path: Option<String>,
    pub version: Option<String>,
    pub core_installed: bool,
    /// `cli_missing` | `core_missing` when a build cannot start.
    pub setup: Option<&'static str>,
    pub help: Vec<String>,
    pub install_cmd: &'static str,
}

pub fn fqbn_for(controller: &str) -> Result<&'static str, String> {
    match controller {
        "uno" => Ok(FQBN_UNO),
        "mega2560" => Ok(FQBN_MEGA2560),
        o => Err(format!("no compile target for board '{o}'")),
    }
}

pub fn setup_help(issue: &str) -> Vec<String> {
    match issue {
        "cli_missing" => vec![
            "Pinboard compiles sketches with arduino-cli, which it did not find.".into(),
            "1. Install the Arduino IDE 2 (it ships arduino-cli), or install arduino-cli.".into(),
            "2. Or point the environment variable PINBOARD_ARDUINO_CLI at the arduino-cli executable.".into(),
            "3. Press Re-check.".into(),
        ],
        "core_missing" => vec![
            "The board package for the Uno and Mega 2560 is not installed.".into(),
            "Install the Arduino AVR core by running this command yourself:".into(),
            CORE_INSTALL_CMD.into(),
            "Pinboard never installs anything by itself.".into(),
        ],
        _ => vec![],
    }
}

pub fn toolchain_status_with(cli: Option<locate::CliLocation>) -> ToolchainStatus {
    let core = cli
        .as_ref()
        .and_then(|c| locate::has_core(&c.path, CORE_AVR))
        .unwrap_or(false);
    let setup = if cli.is_none() {
        Some("cli_missing")
    } else if !core {
        Some("core_missing")
    } else {
        None
    };
    ToolchainStatus {
        cli_found: cli.is_some(),
        cli_path: cli.as_ref().map(|c| c.path.to_string_lossy().into_owned()),
        version: cli.as_ref().map(|c| c.version.clone()),
        core_installed: core,
        setup,
        help: setup.map(setup_help).unwrap_or_default(),
        install_cmd: CORE_INSTALL_CMD,
    }
}

fn diag_dto(d: &Diagnostic) -> DiagDto {
    DiagDto {
        severity: match d.severity {
            Severity::Error => "error",
            Severity::Warning => "warning",
            Severity::Note => "note",
        },
        file: d.file.clone(),
        line: d.line,
        col: d.col,
        message: d.message.clone(),
    }
}

/// What a build needs from the open project.
pub struct BuildPlan {
    pub sketch_dir: PathBuf,
    pub fqbn: &'static str,
    pub controller: String,
}

/// Validates a build request; `Err` is the user-facing refusal.
pub fn plan(
    enabled: Option<bool>,
    sketch_dir: Option<&Path>,
    controller: &str,
    folder_open: bool,
) -> Result<BuildPlan, String> {
    if !folder_open {
        return Err("No project is open.".into());
    }
    if enabled != Some(true) {
        return Err(
            "Programming is turned off for this project. Switch Programming on to verify or upload."
                .into(),
        );
    }
    let dir = sketch_dir.ok_or("The project has no main sketch file (<Name>/<Name>.ino).")?;
    if std::fs::metadata(dir)
        .map(|m| m.permissions().readonly())
        .unwrap_or(true)
    {
        return Err("The project folder is read-only; copy it somewhere writable first.".into());
    }
    Ok(BuildPlan {
        sketch_dir: dir.to_path_buf(),
        fqbn: fqbn_for(controller)?,
        controller: controller.to_string(),
    })
}

impl Backend {
    pub fn build_plan(&self) -> Result<BuildPlan, String> {
        let g = self.lock();
        let f = g.folder.as_ref();
        plan(
            f.and_then(|f| f.meta.program_mode_enabled),
            f.and_then(|f| f.sketch_dir()),
            f.map(|f| f.meta.controller.as_str()).unwrap_or("uno"),
            f.is_some(),
        )
    }

    pub fn toolchain_status(&self) -> ToolchainStatus {
        toolchain_status_with(locate::find_cli())
    }

    /// Compile (and optionally upload) synchronously, emitting events through `emit`.
    pub fn run_build(
        &self,
        plan: &BuildPlan,
        upload: bool,
        cli: Option<PathBuf>,
        emit: &mut dyn FnMut(CompileEventDto),
    ) {
        let base = CompileEventDto {
            upload,
            ..Default::default()
        };
        emit(CompileEventDto {
            kind: "started",
            ..base.clone()
        });
        let mut job = CompileJob::new(SketchSource::Dir(plan.sketch_dir.clone()), plan.fqbn);
        job.cli = cli;
        let handle = compile(job);
        let mut result = None;
        while let Ok(ev) = handle.events.recv() {
            match ev {
                CompileEvent::Line(s, text) => emit(CompileEventDto {
                    kind: "line",
                    stream: Some(if s == Stream::Stderr {
                        "stderr"
                    } else {
                        "stdout"
                    }),
                    text: Some(text),
                    ..base.clone()
                }),
                CompileEvent::Finished(r) => {
                    result = Some(r);
                    break;
                }
            }
        }
        match result {
            Some(Ok(r)) => {
                let mut ev = CompileEventDto {
                    kind: "finished",
                    ok: Some(r.success),
                    diagnostics: r.diagnostics.iter().map(diag_dto).collect(),
                    size: r.sketch_size.map(|s| SizeDto {
                        program_bytes: s.program_bytes,
                        max_program_bytes: s.max_program_bytes,
                        data_bytes: s.data_bytes,
                        max_data_bytes: s.max_data_bytes,
                    }),
                    ..base.clone()
                };
                if r.success && upload {
                    // Programming may have been switched off while the compile ran.
                    let enabled = self
                        .lock()
                        .folder
                        .as_ref()
                        .and_then(|f| f.meta.program_mode_enabled);
                    if let Err(e) = upload_allowed(enabled) {
                        ev.ok = Some(false);
                        ev.error = Some(e);
                    } else {
                        let loaded = r
                            .hex_path
                            .as_ref()
                            .ok_or_else(|| "no hex produced".to_string())
                            .and_then(|p| {
                                self.sim_load_hex(&p.to_string_lossy(), Some(&plan.controller))
                            });
                        match loaded {
                            Ok(()) => {
                                self.lock().controller.emu.send(Command::Run);
                                ev.uploaded = true;
                            }
                            Err(e) => {
                                ev.ok = Some(false);
                                ev.error = Some(format!("Upload failed: {e}"));
                            }
                        }
                    }
                }
                emit(ev);
            }
            other => {
                let (error, setup) = match other {
                    Some(Err(e)) => {
                        let setup = match e {
                            CompileError::CliNotFound => Some("cli_missing"),
                            CompileError::CoreMissing { .. } => Some("core_missing"),
                            _ => None,
                        };
                        (e.to_string(), setup)
                    }
                    _ => ("compile thread ended unexpectedly".to_string(), None),
                };
                emit(CompileEventDto {
                    kind: "finished",
                    ok: Some(false),
                    error: Some(error),
                    setup,
                    ..base
                });
            }
        }
    }
}

#[tauri::command]
pub fn toolchain_status(b: State<Backend>) -> ToolchainStatus {
    b.toolchain_status()
}

/// Whether an upload may load the hex: programming must still be on when the compile finishes.
pub fn upload_allowed(enabled: Option<bool>) -> Result<(), String> {
    if enabled == Some(true) {
        Ok(())
    } else {
        Err("Upload cancelled: programming was turned off".into())
    }
}

/// Clears `BUILDING` when the build thread ends, even if it panics. After a panic the UI is also
/// told the build is over, so it does not stay in the running state.
struct BuildGuard(AppHandle);

impl Drop for BuildGuard {
    fn drop(&mut self) {
        BUILDING.store(false, Ordering::SeqCst);
        if std::thread::panicking() {
            let _ = self.0.emit(
                "compile-event",
                CompileEventDto {
                    kind: "finished",
                    ok: Some(false),
                    error: Some("The build stopped unexpectedly.".into()),
                    ..Default::default()
                },
            );
        }
    }
}

/// Starts a verify (`upload = false`) or upload build; progress arrives as `compile-event`s.
/// Returns an error string when the build is refused before starting.
#[tauri::command]
pub fn program_build(app: AppHandle, b: State<Backend>, upload: bool) -> Result<(), String> {
    let plan = b.build_plan()?;
    if BUILDING.swap(true, Ordering::SeqCst) {
        return Err("A build is already running.".into());
    }
    let spawned = std::thread::Builder::new().spawn(move || {
        let _guard = BuildGuard(app.clone());
        let backend = app.state::<Backend>();
        let h = app.clone();
        backend.run_build(&plan, upload, None, &mut |ev| {
            let _ = h.emit("compile-event", ev);
        });
    });
    if let Err(e) = spawned {
        BUILDING.store(false, Ordering::SeqCst);
        return Err(format!("Could not start the build: {e}"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upload_refused_unless_programming_on() {
        assert!(upload_allowed(Some(true)).is_ok());
        for e in [None, Some(false)] {
            assert_eq!(
                upload_allowed(e).unwrap_err(),
                "Upload cancelled: programming was turned off"
            );
        }
    }

    #[test]
    fn fqbn_mapping() {
        assert_eq!(fqbn_for("uno").unwrap(), "arduino:avr:uno");
        assert_eq!(fqbn_for("mega2560").unwrap(), "arduino:avr:mega");
        assert!(fqbn_for("esp32").is_err());
    }

    #[test]
    fn plan_refuses_disabled_and_missing() {
        let tmp = tempfile::tempdir().unwrap();
        let d = tmp.path();
        let err = |r: Result<BuildPlan, String>| r.err().unwrap();
        assert!(err(plan(Some(true), Some(d), "uno", false)).contains("No project"));
        for e in [None, Some(false)] {
            assert!(err(plan(e, Some(d), "uno", true)).contains("turned off"));
        }
        assert!(err(plan(Some(true), None, "uno", true)).contains("main sketch"));
        assert!(plan(Some(true), Some(d), "uno", true).is_ok());
    }

    #[test]
    #[allow(clippy::permissions_set_readonly_false)]
    fn plan_refuses_read_only() {
        let tmp = tempfile::tempdir().unwrap();
        let mut p = std::fs::metadata(tmp.path()).unwrap().permissions();
        p.set_readonly(true);
        std::fs::set_permissions(tmp.path(), p.clone()).unwrap();
        let r = plan(Some(true), Some(tmp.path()), "uno", true);
        p.set_readonly(false);
        std::fs::set_permissions(tmp.path(), p).unwrap();
        assert!(r.err().unwrap().contains("read-only"));
    }

    #[test]
    fn status_reports_missing_cli_with_help() {
        let s = toolchain_status_with(None);
        assert_eq!(s.setup, Some("cli_missing"));
        assert!(!s.cli_found && s.help.iter().any(|l| l.contains("PINBOARD_ARDUINO_CLI")));
        assert!(setup_help("core_missing")
            .iter()
            .any(|l| l == CORE_INSTALL_CMD));
    }

    #[test]
    fn diag_mapping() {
        let d = Diagnostic {
            severity: Severity::Warning,
            file: Some("a.ino".into()),
            line: Some(3),
            col: None,
            message: "m".into(),
        };
        let o = diag_dto(&d);
        assert_eq!((o.severity, o.line), ("warning", Some(3)));
    }

    #[test]
    fn build_with_missing_cli_finishes_with_error() {
        let tmp = tempfile::tempdir().unwrap();
        let b = Backend::new(
            pinboard_engine::state::data_dir(),
            tmp.path().join("r.json"),
        )
        .unwrap();
        let plan = BuildPlan {
            sketch_dir: tmp.path().to_path_buf(),
            fqbn: FQBN_UNO,
            controller: "uno".into(),
        };
        let mut evs = Vec::new();
        b.run_build(
            &plan,
            true,
            Some(tmp.path().join("no-such-cli")),
            &mut |e| evs.push(e),
        );
        assert_eq!(evs.first().unwrap().kind, "started");
        let last = evs.last().unwrap();
        assert_eq!(last.kind, "finished");
        assert_eq!(last.ok, Some(false));
        assert!(!last.uploaded);
    }

    /// Fake arduino-cli whose `compile` copies a real blink hex into `--output-dir`.
    #[cfg(unix)]
    fn fake_cli_with_hex(dir: &Path) -> PathBuf {
        use std::os::unix::fs::PermissionsExt;
        let hex = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../firmware/out/blink_uno.hex");
        let script = format!(
            "#!/bin/sh\ncase \"$1\" in\n version) echo '{{\"VersionString\":\"9.9.9\"}}';;\n core) echo '{{\"platforms\":[{{\"id\":\"arduino:avr\"}}]}}';;\n compile) while [ $# -gt 0 ]; do [ \"$1\" = --output-dir ] && out=\"$2\"; shift; done; cp '{}' \"$out/x.ino.hex\";;\nesac\n",
            hex.display()
        );
        let p = dir.join("arduino-cli");
        std::fs::write(&p, script).unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
        p
    }

    #[cfg(unix)]
    fn upload_run(enabled: Option<bool>) -> Vec<CompileEventDto> {
        let tmp = tempfile::tempdir().unwrap();
        let b = Backend::new(
            pinboard_engine::state::data_dir(),
            tmp.path().join("r.json"),
        )
        .unwrap();
        b.project_create(tmp.path().to_str().unwrap(), "Proj", "", "uno")
            .unwrap();
        b.set_program_mode_enabled(enabled).unwrap();
        std::fs::write(
            tmp.path().join("Proj").join("Proj.ino"),
            "void setup(){}\nvoid loop(){}\n",
        )
        .unwrap();
        let sketch_dir = b
            .lock()
            .folder
            .as_ref()
            .unwrap()
            .sketch_dir()
            .unwrap()
            .to_path_buf();
        let plan = BuildPlan {
            sketch_dir,
            fqbn: FQBN_UNO,
            controller: "uno".into(),
        };
        let cli = fake_cli_with_hex(tmp.path());
        let mut evs = Vec::new();
        b.run_build(&plan, true, Some(cli), &mut |e| evs.push(e));
        evs
    }

    #[cfg(unix)]
    #[test]
    fn upload_recheck_cancels_when_programming_turned_off() {
        let last = upload_run(Some(false)).pop().unwrap();
        assert_eq!(last.kind, "finished");
        assert_eq!(last.ok, Some(false));
        assert!(!last.uploaded);
        assert_eq!(
            last.error.as_deref(),
            Some("Upload cancelled: programming was turned off")
        );
    }

    #[cfg(unix)]
    #[test]
    fn upload_proceeds_when_programming_on() {
        let last = upload_run(Some(true)).pop().unwrap();
        assert_eq!(last.ok, Some(true), "{:?}", last.error);
        assert!(last.uploaded);
    }
}
