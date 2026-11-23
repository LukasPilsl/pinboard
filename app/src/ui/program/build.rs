//! Verify / Upload flow of Program mode. Everything except `drive`/`request` is egui-free so
//! the state machine, the CLI flow and the upload can be tested headless.
//!
//! Verify: `current_sketch()` -> `CompileJob` -> `toolchain::compile` on its own thread; the
//! UI thread only drains the event channel (`BuildRunner::poll`). Upload = Verify, then the
//! hex text goes to the emulator (`Command::Load` + `Run`) like the Build-mode Load path.
use super::{DrawerTab, SketchSnapshot};
use crate::emulator::{Command, EmulatorHandle};
use crate::program;
use crate::state::{board_toml, BOARDS};
use crate::toolchain::compile::{
    self, CompileError, CompileEvent, CompileHandle, CompileJob, SketchSource,
};
use crate::toolchain::diagnostics::{Diagnostic, Severity, SizeInfo};
use crate::toolchain::{sketch, FQBN_MEGA2560, FQBN_UNO};
use crate::ui::shell::{self, ToastTone};
use crate::ui::UiCtx;
use pinboard_core::board::Board;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Output lines kept (older ones are dropped) so a chatty compile cannot grow without bound.
pub const MAX_OUTPUT_LINES: usize = 20_000;
/// Events handled per frame, so a flood cannot stall a frame.
const EVENTS_PER_POLL: usize = 2000;

/// What the user must install before compiling works.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SetupIssue {
    CliMissing,
    CoreMissing,
}

/// The compile state machine.
#[derive(Debug, Clone, Default)]
pub enum BuildState {
    #[default]
    Idle,
    Compiling {
        started: Instant,
    },
    Succeeded(Summary),
    Failed(Vec<Diagnostic>),
    Cancelled,
    /// arduino-cli or the AVR core is missing (shown by `setup_help`).
    NeedsSetup(SetupIssue),
}

impl BuildState {
    /// One-line status for the drawer header.
    pub fn label(&self) -> String {
        match self {
            BuildState::Idle => String::new(),
            BuildState::Compiling { started } => {
                format!("Compiling... {}s", started.elapsed().as_secs())
            }
            BuildState::Succeeded(s) => {
                format!(
                    "Compiled in {:.1}s, {} warning(s)",
                    s.duration.as_secs_f32(),
                    s.warnings
                )
            }
            BuildState::Failed(d) => {
                let n = d.iter().filter(|d| d.severity == Severity::Error).count();
                format!("Compilation failed: {n} error(s)")
            }
            BuildState::Cancelled => "Cancelled".into(),
            BuildState::NeedsSetup(i) => super::setup_help::title(*i).into(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Summary {
    pub size: Option<SizeInfo>,
    pub duration: Duration,
    pub warnings: usize,
}

/// What the UI has to do after an event was folded in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Notice {
    Success(String),
    Failure(String),
    Cancelled,
    /// Upload requested and the compile succeeded: load this hex text.
    UploadReady(String),
}

/// Owns the running compile and everything the drawers show. Not `Clone`-able in a useful
/// way (a thread handle): cloning gives an idle runner with the same text.
#[derive(Default)]
pub struct BuildRunner {
    handle: Option<CompileHandle>,
    pub state: BuildState,
    pub output: Vec<String>,
    pub diagnostics: Vec<Diagnostic>,
    upload_pending: bool,
    /// Board the running/last job was compiled for (guards the upload target).
    pub job_board: String,
    /// Frames waited for the emulator to confirm an upload (None = not waiting).
    awaiting_load: Option<u32>,
    /// Last request was an upload (used by the setup panel's Re-check).
    pub last_was_upload: bool,
    /// 0..=1 while an upload runs, kept at 1 after it completes; None otherwise.
    pub upload_progress: Option<f32>,
    /// CLI to use instead of `find_cli()` (tests).
    pub cli_override: Option<PathBuf>,
}

impl std::fmt::Debug for BuildRunner {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BuildRunner")
            .field("state", &self.state)
            .field("lines", &self.output.len())
            .finish()
    }
}

impl Clone for BuildRunner {
    fn clone(&self) -> Self {
        BuildRunner {
            handle: None,
            state: match self.state {
                BuildState::Compiling { .. } => BuildState::Idle,
                ref s => s.clone(),
            },
            output: self.output.clone(),
            diagnostics: self.diagnostics.clone(),
            upload_pending: false,
            job_board: self.job_board.clone(),
            awaiting_load: None,
            last_was_upload: self.last_was_upload,
            upload_progress: self.upload_progress,
            cli_override: self.cli_override.clone(),
        }
    }
}

impl BuildRunner {
    pub fn is_busy(&self) -> bool {
        matches!(self.state, BuildState::Compiling { .. })
    }

    pub fn push_line(&mut self, text: impl Into<String>) {
        self.output.push(text.into());
        if self.output.len() > MAX_OUTPUT_LINES {
            let drop = self.output.len() - MAX_OUTPUT_LINES;
            self.output.drain(..drop);
        }
    }

    /// Start a compile; false (and nothing happens) when one is already running.
    pub fn start(&mut self, mut job: CompileJob, upload: bool) -> bool {
        if self.is_busy() {
            return false;
        }
        if job.cli.is_none() {
            job.cli = self.cli_override.clone();
        }
        self.output.clear();
        self.diagnostics.clear();
        self.upload_pending = upload;
        self.last_was_upload = upload;
        self.upload_progress = None;
        self.push_line(if upload {
            "Compiling sketch before upload..."
        } else {
            "Compiling sketch..."
        });
        self.state = BuildState::Compiling {
            started: Instant::now(),
        };
        self.handle = Some(compile::compile(job));
        true
    }

    /// Ask the compiler to stop; the state changes to `Cancelled` when it has.
    pub fn cancel(&self) {
        if let Some(h) = &self.handle {
            h.cancel();
        }
    }

    /// Record a failure that happened before a compile could start (no sketch, bad name).
    pub fn fail_early(&mut self, msg: &str) -> Notice {
        self.output.clear();
        self.diagnostics.clear();
        self.job_board.clear();
        self.awaiting_load = None;
        self.push_line(format!("error: {msg}"));
        self.state = BuildState::Failed(Vec::new());
        Notice::Failure(msg.to_string())
    }

    /// Drain pending events (never blocks).
    pub fn poll(&mut self) -> Vec<Notice> {
        let mut notices = Vec::new();
        let mut events = Vec::new();
        let mut gone = false;
        if let Some(h) = &self.handle {
            for _ in 0..EVENTS_PER_POLL {
                match h.events.try_recv() {
                    Ok(ev) => {
                        let fin = matches!(ev, CompileEvent::Finished(_));
                        events.push(ev);
                        if fin {
                            break;
                        }
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => break,
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        gone = true;
                        break;
                    }
                }
            }
        }
        for ev in events {
            notices.extend(self.on_event(ev));
        }
        if gone && self.is_busy() {
            self.handle = None;
            let msg = "the compiler thread ended unexpectedly";
            self.push_line(format!("error: {msg}"));
            self.state = BuildState::Failed(Vec::new());
            notices.push(Notice::Failure(msg.into()));
        }
        notices
    }

    /// Fold one compiler event into the state (pure apart from `self`).
    pub fn on_event(&mut self, ev: CompileEvent) -> Vec<Notice> {
        match ev {
            CompileEvent::Line(_, text) => {
                self.push_line(text);
                Vec::new()
            }
            CompileEvent::Finished(r) => {
                self.handle = None;
                let upload = std::mem::take(&mut self.upload_pending);
                match r {
                    Ok(res) if res.success && res.hex_text.is_some() => {
                        let hex = res.hex_text.clone().unwrap_or_default();
                        let warnings = res
                            .diagnostics
                            .iter()
                            .filter(|d| d.severity == Severity::Warning)
                            .count();
                        let summary = Summary {
                            size: res.sketch_size,
                            duration: res.duration,
                            warnings,
                        };
                        self.diagnostics = res.diagnostics.clone();
                        self.push_line("");
                        for l in summary_lines(summary.size.as_ref()) {
                            self.push_line(l);
                        }
                        self.state = BuildState::Succeeded(summary);
                        let mut n = vec![Notice::Success("Done compiling".into())];
                        if upload {
                            n.push(Notice::UploadReady(hex));
                        }
                        n
                    }
                    Ok(res) => {
                        let msg = first_error(&res.diagnostics)
                            .unwrap_or_else(|| "the compiler reported an error".into());
                        self.diagnostics = res.diagnostics.clone();
                        self.push_line("");
                        self.push_line(format!("Compilation error: {msg}"));
                        self.state = BuildState::Failed(res.diagnostics);
                        vec![Notice::Failure(msg)]
                    }
                    Err(CompileError::Cancelled) => {
                        self.push_line("Compilation cancelled.");
                        self.state = BuildState::Cancelled;
                        vec![Notice::Cancelled]
                    }
                    Err(e) => {
                        let issue = match e {
                            CompileError::CliNotFound => Some(SetupIssue::CliMissing),
                            CompileError::CoreMissing { .. } => Some(SetupIssue::CoreMissing),
                            _ => None,
                        };
                        self.push_line(format!("error: {e}"));
                        self.state = match issue {
                            Some(i) => BuildState::NeedsSetup(i),
                            None => BuildState::Failed(Vec::new()),
                        };
                        vec![Notice::Failure(e.to_string())]
                    }
                }
            }
        }
    }

    pub fn setup_issue(&self) -> Option<SetupIssue> {
        match self.state {
            BuildState::NeedsSetup(i) => Some(i),
            _ => None,
        }
    }
}

/// First error message of a diagnostics list (`None` when there is no error entry).
pub fn first_error(diags: &[Diagnostic]) -> Option<String> {
    diags
        .iter()
        .find(|d| d.severity == Severity::Error)
        .map(|d| d.message.clone())
}

fn pct(used: u64, max: u64) -> u64 {
    if max == 0 {
        0
    } else {
        used.saturating_mul(100) / max
    }
}

/// The two Arduino IDE summary lines (empty when the size is unknown).
pub fn summary_lines(size: Option<&SizeInfo>) -> Vec<String> {
    let Some(s) = size else { return Vec::new() };
    vec![
        format!(
            "Sketch uses {} bytes ({}%) of program storage space. Maximum is {} bytes.",
            s.program_bytes,
            pct(s.program_bytes, s.max_program_bytes),
            s.max_program_bytes
        ),
        format!(
            "Global variables use {} bytes ({}%) of dynamic memory, {} bytes left for local variables. Maximum is {} bytes.",
            s.data_bytes,
            pct(s.data_bytes, s.max_data_bytes),
            s.max_data_bytes.saturating_sub(s.data_bytes),
            s.max_data_bytes
        ),
    ]
}

/// FQBN for a board directory name (`uno`, `mega2560`).
pub fn fqbn_for(board: &str) -> &'static str {
    if board == "mega2560" {
        FQBN_MEGA2560
    } else {
        FQBN_UNO
    }
}

/// Display name of a board directory name.
pub fn board_title(board: &str) -> &'static str {
    BOARDS
        .iter()
        .find(|b| b.0 == board)
        .map_or("Arduino Uno", |b| b.1)
}

/// Turn the editor's sketch into a compile job. Errors are user-facing.
pub fn build_job(sk: &SketchSnapshot, board: &str) -> Result<CompileJob, String> {
    let fqbn = fqbn_for(board);
    let source = match (&sk.dir, sk.files.as_slice()) {
        (_, []) => return Err("No sketch to compile: open or create a sketch first".into()),
        (Some(dir), files) if files.len() > 1 => SketchSource::Dir(dir.clone()),
        (None, files) if files.len() > 1 => {
            return Err("Save the sketch before compiling (it has several files)".into())
        }
        (_, files) => {
            let mut name: String = sk
                .name
                .trim_end_matches(".ino")
                .chars()
                .map(|c| {
                    if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                        c
                    } else {
                        '_'
                    }
                })
                .collect();
            if name.starts_with('-') {
                name.replace_range(..1, "_");
            }
            if sketch::sanitize_name(&name).is_err() {
                name = "sketch".into();
            }
            SketchSource::Text {
                name,
                text: files[0].1.clone(),
            }
        }
    };
    Ok(CompileJob::new(source, fqbn))
}

/// Result of loading a hex into the virtual board.
#[derive(Debug)]
pub struct UploadReport {
    pub lines: Vec<String>,
    /// `program::analyze` warnings (size / MCU mismatch).
    pub warnings: Vec<String>,
    pub view: Option<program::ProgramView>,
    pub bytes: usize,
}

/// Load `hex` into the emulator and run it (restarting a running program).
pub fn upload_hex(
    emu: &EmulatorHandle,
    data_dir: &Path,
    board: &str,
    hex: &str,
) -> Result<UploadReport, String> {
    let toml = board_toml(data_dir, board);
    let b = Board::load(&toml).map_err(|e| format!("board: {e}"))?;
    let view = program::view("sketch (compiled in Pinboard)", hex, board, &b);
    let bytes = view.info.programmed;
    let lines = vec![
        format!(
            "Uploading to Pinboard virtual board ({})...",
            board_title(board)
        ),
        format!("Programming {bytes} bytes..."),
        "Upload complete (virtual board, no serial port used)".to_string(),
    ];
    let warnings = if view.info.fits_board {
        Vec::new()
    } else {
        view.info.warnings.clone()
    };
    emu.send(Command::Load {
        board_toml: toml,
        hex: hex.to_string(),
    });
    emu.send(Command::Run);
    Ok(UploadReport {
        lines,
        warnings,
        view: Some(view),
        bytes,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Verify,
    Upload,
}

/// Cmd/Ctrl+R = Verify, Cmd/Ctrl+U = Upload; only in Program mode.
pub fn shortcut(ctx: &egui::Context, mode: crate::state::Mode, modal: bool) -> Option<Action> {
    if mode != crate::state::Mode::Program || modal {
        return None;
    }
    ctx.input_mut(|i| {
        if i.consume_key(egui::Modifiers::COMMAND, egui::Key::R) {
            Some(Action::Verify)
        } else if i.consume_key(egui::Modifiers::COMMAND, egui::Key::U) {
            Some(Action::Upload)
        } else {
            None
        }
    })
}

/// Start Verify/Upload from the UI (ignored while a compile runs).
pub fn request(cx: &mut UiCtx, ctx: &egui::Context, action: Action) {
    if cx.state.program_ui.build.is_busy() {
        return;
    }
    let upload = action == Action::Upload;
    cx.state.panels.program_drawer_open = true;
    cx.state.program_ui.drawer = DrawerTab::Output;
    let job = match cx.state.program_ui.current_sketch() {
        Some(sk) => build_job(&sk, &cx.state.board),
        None => Err("No sketch to compile: open or create a sketch first".into()),
    };
    match job {
        Ok(job) => {
            cx.state.program_ui.build.job_board = cx.state.board.clone();
            cx.state.program_ui.build.start(job, upload);
            cx.state.program_ui.diagnostics.clear();
        }
        Err(msg) => {
            let n = cx.state.program_ui.build.fail_early(&msg);
            handle_notice(cx, ctx, n);
        }
    }
    ctx.request_repaint();
}

/// Per frame: drain compiler events and apply their effects. Cheap when idle.
pub fn drive(cx: &mut UiCtx, ctx: &egui::Context) {
    check_load(cx, ctx);
    if !cx.state.program_ui.build.is_busy() {
        return;
    }
    let notices = cx.state.program_ui.build.poll();
    cx.state.program_ui.diagnostics = cx.state.program_ui.build.diagnostics.clone();
    for n in notices {
        handle_notice(cx, ctx, n);
    }
    if cx.state.program_ui.build.is_busy() {
        ctx.request_repaint_after(Duration::from_millis(50));
    }
}

/// After an upload: confirm the emulator accepted the Load before saying "Done uploading".
fn check_load(cx: &mut UiCtx, ctx: &egui::Context) {
    let Some(n) = cx.state.program_ui.build.awaiting_load else {
        return;
    };
    let snap = cx.snap;
    let b = &mut cx.state.program_ui.build;
    if let Some(e) = &snap.error {
        b.awaiting_load = None;
        b.upload_progress = None;
        b.push_line(format!("error: upload failed: {e}"));
        shell::push_toast_tone(
            cx.state,
            ctx,
            &format!("Upload error: {e}"),
            ToastTone::Error,
        );
    } else if n >= 2 && snap.loaded {
        b.awaiting_load = None;
        shell::push_toast_tone(cx.state, ctx, "Done uploading", ToastTone::Success);
    } else if n >= 120 {
        b.awaiting_load = None;
        b.upload_progress = None;
        b.push_line("error: upload failed: emulator did not confirm the load");
        shell::push_toast_tone(
            cx.state,
            ctx,
            "Upload error: emulator did not confirm",
            ToastTone::Error,
        );
    } else {
        b.awaiting_load = Some(n + 1);
        ctx.request_repaint_after(Duration::from_millis(16));
    }
}

fn handle_notice(cx: &mut UiCtx, ctx: &egui::Context, n: Notice) {
    match n {
        Notice::Success(m) => shell::push_toast_tone(cx.state, ctx, &m, ToastTone::Success),
        Notice::Failure(m) => {
            let first = m.lines().next().unwrap_or("").to_string();
            let text = if cx.state.program_ui.build.setup_issue().is_some() {
                first
            } else {
                format!("Compilation error: {first}")
            };
            shell::push_toast_tone(cx.state, ctx, &text, ToastTone::Error);
            cx.state.program_ui.diagnostics = cx.state.program_ui.build.diagnostics.clone();
        }
        Notice::Cancelled => shell::push_toast(cx.state, ctx, "Compilation cancelled"),
        Notice::UploadReady(hex) => {
            let board = cx.state.board.clone();
            if board != cx.state.program_ui.build.job_board {
                let b = &mut cx.state.program_ui.build;
                b.push_line("error: board changed during compile, upload skipped");
                b.upload_progress = None;
                shell::push_toast_tone(
                    cx.state,
                    ctx,
                    "Board changed during compile, upload skipped",
                    ToastTone::Error,
                );
                return;
            }
            match upload_hex(cx.emu, cx.data_dir, &board, &hex) {
                Ok(rep) => {
                    let b = &mut cx.state.program_ui.build;
                    for l in &rep.lines {
                        b.push_line(l.clone());
                    }
                    for w in &rep.warnings {
                        b.push_line(format!("warning: {w}"));
                    }
                    b.upload_progress = Some(1.0);
                    cx.serial_log.clear();
                    cx.state.running = false;
                    cx.state.load_error = None;
                    cx.state.status_hint = Some(format!(
                        "Uploaded sketch to virtual board: {} bytes",
                        rep.bytes
                    ));
                    cx.state.load_warning = (!rep.warnings.is_empty()).then(|| {
                        format!(
                            "sketch may not run on this board: {}",
                            rep.warnings.join("; ")
                        )
                    });
                    cx.state.program = rep.view;
                    cx.state.program_ui.build.awaiting_load = Some(0);
                }
                Err(e) => {
                    cx.state
                        .program_ui
                        .build
                        .push_line(format!("error: upload failed: {e}"));
                    shell::push_toast_tone(
                        cx.state,
                        ctx,
                        &format!("Upload error: {e}"),
                        ToastTone::Error,
                    );
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
