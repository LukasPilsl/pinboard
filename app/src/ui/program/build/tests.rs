use super::*;
use crate::toolchain::compile::{CompileResult, Stream};
use crate::toolchain::locate;
use crate::ui::program::ProgramUi;
use std::sync::atomic::{AtomicU32, Ordering};

fn repo(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(rel)
}

fn size() -> SizeInfo {
    SizeInfo {
        program_bytes: 1318,
        max_program_bytes: 32256,
        data_bytes: 9,
        max_data_bytes: 2048,
    }
}

fn result(success: bool, diags: Vec<Diagnostic>, hex: Option<&str>) -> CompileResult {
    CompileResult {
        success,
        hex_path: None,
        hex_text: hex.map(String::from),
        out_dir: None,
        sketch_size: Some(size()),
        diagnostics: diags,
        raw_output: String::new(),
        duration: Duration::from_millis(1500),
    }
}

fn diag(sev: Severity, msg: &str) -> Diagnostic {
    Diagnostic {
        severity: sev,
        file: Some("t.ino".into()),
        line: Some(3),
        col: Some(1),
        message: msg.into(),
    }
}

fn started(upload: bool) -> BuildRunner {
    BuildRunner {
        state: BuildState::Compiling {
            started: Instant::now(),
        },
        upload_pending: upload,
        ..Default::default()
    }
}

// ---- (a) state machine, pure ----

#[test]
fn success_folds_to_succeeded_with_summary_and_upload_notice() {
    let mut r = started(true);
    assert!(r
        .on_event(CompileEvent::Line(Stream::Stdout, "hello".into()))
        .is_empty());
    let n = r.on_event(CompileEvent::Finished(Ok(result(
        true,
        vec![diag(Severity::Warning, "unused")],
        Some(":00000001FF\n"),
    ))));
    assert_eq!(
        n,
        vec![
            Notice::Success("Done compiling".into()),
            Notice::UploadReady(":00000001FF\n".into())
        ]
    );
    match &r.state {
        BuildState::Succeeded(s) => assert_eq!(s.warnings, 1),
        s => panic!("{s:?}"),
    }
    assert!(r
        .output
        .iter()
        .any(|l| l.starts_with("Sketch uses 1318 bytes (4%)")));
    assert!(!r.is_busy());
}

#[test]
fn verify_only_has_no_upload_notice() {
    let mut r = started(false);
    let n = r.on_event(CompileEvent::Finished(Ok(result(true, vec![], Some("x")))));
    assert_eq!(n, vec![Notice::Success("Done compiling".into())]);
}

#[test]
fn failure_folds_to_failed_with_first_error() {
    let mut r = started(true);
    let d = vec![
        diag(Severity::Warning, "w"),
        diag(Severity::Error, "expected ';'"),
    ];
    let n = r.on_event(CompileEvent::Finished(Ok(result(false, d.clone(), None))));
    assert_eq!(n, vec![Notice::Failure("expected ';'".into())]);
    assert!(matches!(&r.state, BuildState::Failed(x) if *x == d));
    assert_eq!(r.diagnostics, d);
}

#[test]
fn success_without_hex_is_a_failure() {
    let mut r = started(false);
    let n = r.on_event(CompileEvent::Finished(Ok(result(true, vec![], None))));
    assert!(matches!(n[0], Notice::Failure(_)));
    assert!(matches!(r.state, BuildState::Failed(_)));
}

#[test]
fn cancel_and_setup_errors_fold() {
    let mut r = started(false);
    let n = r.on_event(CompileEvent::Finished(Err(CompileError::Cancelled)));
    assert_eq!(n, vec![Notice::Cancelled]);
    assert!(matches!(r.state, BuildState::Cancelled));
    let mut r = started(false);
    r.on_event(CompileEvent::Finished(Err(CompileError::CliNotFound)));
    assert_eq!(r.setup_issue(), Some(SetupIssue::CliMissing));
    let mut r = started(false);
    r.on_event(CompileEvent::Finished(Err(CompileError::CoreMissing {
        fqbn: FQBN_UNO.into(),
    })));
    assert_eq!(r.setup_issue(), Some(SetupIssue::CoreMissing));
    let mut r = started(false);
    r.on_event(CompileEvent::Finished(Err(CompileError::Timeout)));
    assert!(matches!(r.state, BuildState::Failed(_)));
    assert!(r.setup_issue().is_none());
}

#[test]
fn output_is_bounded_and_labels_never_panic() {
    let mut r = BuildRunner::default();
    for i in 0..MAX_OUTPUT_LINES + 10 {
        r.push_line(format!("l{i}"));
    }
    assert_eq!(r.output.len(), MAX_OUTPUT_LINES);
    assert_eq!(r.output[0], "l10");
    for s in [
        BuildState::Idle,
        BuildState::Cancelled,
        BuildState::Failed(vec![]),
        BuildState::NeedsSetup(SetupIssue::CliMissing),
        BuildState::Compiling {
            started: Instant::now(),
        },
    ] {
        let _ = s.label();
    }
}

// ---- (g) summary wording ----

#[test]
fn summary_wording_matches_arduino() {
    let l = summary_lines(Some(&size()));
    assert_eq!(
        l[0],
        "Sketch uses 1318 bytes (4%) of program storage space. Maximum is 32256 bytes."
    );
    assert_eq!(
        l[1],
        "Global variables use 9 bytes (0%) of dynamic memory, 2039 bytes left for local variables. Maximum is 2048 bytes."
    );
    assert!(summary_lines(None).is_empty());
    let full = SizeInfo {
        program_bytes: 32256,
        max_program_bytes: 32256,
        data_bytes: 3000,
        max_data_bytes: 2048,
    };
    let l = summary_lines(Some(&full));
    assert!(l[0].contains("(100%)"));
    assert!(l[1].contains("0 bytes left") && l[1].contains("(146%)"));
    let zero = SizeInfo {
        program_bytes: 5,
        max_program_bytes: 0,
        data_bytes: 5,
        max_data_bytes: 0,
    };
    assert_eq!(summary_lines(Some(&zero)).len(), 2);
}

#[test]
fn fqbn_and_titles() {
    assert_eq!(fqbn_for("uno"), FQBN_UNO);
    assert_eq!(fqbn_for("mega2560"), FQBN_MEGA2560);
    assert_eq!(board_title("mega2560"), "Arduino Mega 2560");
    assert_eq!(
        crate::ui::program::toolbar::board_port_label("uno"),
        "Pinboard virtual board (Arduino Uno) - virtual port"
    );
}

#[test]
fn build_job_from_snapshot() {
    let sk = |dir: Option<&str>, n: usize, name: &str| SketchSnapshot {
        name: name.into(),
        dir: dir.map(PathBuf::from),
        files: (0..n)
            .map(|i| (format!("f{i}.ino"), "void setup(){}".into()))
            .collect(),
    };
    assert!(build_job(&sk(None, 0, "a"), "uno").is_err());
    let j = build_job(&sk(None, 1, "My sketch.ino"), "mega2560").unwrap();
    assert_eq!(j.fqbn, FQBN_MEGA2560);
    assert!(matches!(&j.source, SketchSource::Text { name, .. } if name == "My_sketch"));
    assert!(build_job(&sk(None, 2, "a"), "uno").is_err());
    let j = build_job(&sk(Some("/tmp/a"), 2, "a"), "uno").unwrap();
    assert!(matches!(j.source, SketchSource::Dir(_)));
    let j = build_job(&sk(None, 1, "-bad"), "uno").unwrap();
    assert!(matches!(&j.source, SketchSource::Text { name, .. } if name == "_bad"));
}

#[test]
fn default_current_sketch_reads_open_tab() {
    let mut ui = ProgramUi::default();
    assert!(ui.current_sketch().is_none());
    ui.open = Some(crate::ui::program::OpenSketch {
        name: "Blink.ino".into(),
        text: "x".into(),
        numbers: String::new(),
    });
    let s = ui.current_sketch().unwrap();
    assert_eq!(s.files, vec![("Blink.ino".to_string(), "x".to_string())]);
    ui.goto_line("Blink.ino", 1, 1); // default no-op must not panic
}

// ---- (h) shortcuts ----

#[test]
fn shortcuts_only_fire_in_program_mode() {
    use crate::state::Mode;
    let key = |k: egui::Key| egui::RawInput {
        events: vec![egui::Event::Key {
            key: k,
            physical_key: Some(k),
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::COMMAND,
        }],
        modifiers: egui::Modifiers::COMMAND,
        ..Default::default()
    };
    let run = |k: egui::Key, mode: Mode, modal: bool| {
        let ctx = egui::Context::default();
        let mut out = None;
        let _ = ctx.run(key(k), |ctx| out = shortcut(ctx, mode, modal));
        out
    };
    assert_eq!(
        run(egui::Key::R, Mode::Program, false),
        Some(Action::Verify)
    );
    assert_eq!(
        run(egui::Key::U, Mode::Program, false),
        Some(Action::Upload)
    );
    assert_eq!(run(egui::Key::R, Mode::Build, false), None);
    assert_eq!(run(egui::Key::U, Mode::Build, false), None);
    assert_eq!(run(egui::Key::R, Mode::Program, true), None);
}

// ---- fake CLI flows (unix only) ----

fn tmp(prefix: &str) -> PathBuf {
    static N: AtomicU32 = AtomicU32::new(0);
    let d = std::env::temp_dir().join(format!(
        "pbbuild-{prefix}-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::SeqCst)
    ));
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[cfg(unix)]
fn fake_cli(core_json: &str, compile_body: &str) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let p = tmp("fake").join("arduino-cli");
    let script = format!(
        "#!/bin/sh\ncase \"$1\" in\n version) echo '{{\"VersionString\":\"9.9.9\"}}';;\n core) echo '{core_json}';;\n compile) {compile_body};;\nesac\n"
    );
    std::fs::write(&p, script).unwrap();
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
    p
}

const CORE_OK: &str = "{\"platforms\":[{\"id\":\"arduino:avr\"}]}";

#[cfg(unix)]
fn copy_blink_body() -> String {
    format!(
        "while [ $# -gt 0 ]; do [ \"$1\" = --output-dir ] && o=\"$2\"; shift; done; echo 'Sketch uses 1318 bytes (4%) of program storage space. Maximum is 32256 bytes.'; echo 'Global variables use 9 bytes (0%) of dynamic memory, leaving 2039 bytes for local variables. Maximum is 2048 bytes.'; cp '{}' \"$o/t.ino.hex\"",
        repo("firmware/out/blink_uno.hex").display()
    )
}

fn snapshot() -> SketchSnapshot {
    SketchSnapshot {
        name: "t".into(),
        dir: None,
        files: vec![("t.ino".into(), "void setup(){}\nvoid loop(){}\n".into())],
    }
}

fn pump(r: &mut BuildRunner) -> Vec<Notice> {
    let end = Instant::now() + Duration::from_secs(60);
    let mut all = Vec::new();
    while r.is_busy() && Instant::now() < end {
        all.extend(r.poll());
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(!r.is_busy(), "compile did not finish");
    all
}

fn runner_with(cli: PathBuf, upload: bool) -> BuildRunner {
    let mut r = BuildRunner {
        cli_override: Some(cli),
        ..Default::default()
    };
    let job = build_job(&snapshot(), "uno").unwrap();
    assert!(r.start(job.clone(), upload));
    assert!(
        !r.start(job, upload),
        "a second start must be refused while compiling"
    );
    r
}

#[cfg(unix)]
#[test]
fn verify_and_upload_through_fake_cli_runs_the_program() {
    let mut r = runner_with(fake_cli(CORE_OK, &copy_blink_body()), true);
    let notices = pump(&mut r);
    assert!(
        matches!(r.state, BuildState::Succeeded(_)),
        "{:?}\n{:?}",
        r.state,
        r.output
    );
    let hex = notices
        .iter()
        .find_map(|n| match n {
            Notice::UploadReady(h) => Some(h.clone()),
            _ => None,
        })
        .expect("upload notice");
    assert!(r
        .output
        .iter()
        .any(|l| l.contains("Sketch uses 1318 bytes (4%)")));
    let emu = EmulatorHandle::spawn();
    let rep = upload_hex(&emu, &repo(""), "uno", &hex).unwrap();
    assert!(rep.lines[0].starts_with("Uploading to Pinboard virtual board"));
    assert!(rep.lines[1].starts_with("Programming "));
    assert_eq!(
        rep.lines[2],
        "Upload complete (virtual board, no serial port used)"
    );
    assert!(rep.warnings.is_empty(), "{:?}", rep.warnings);
    emu.send(Command::SetSpeed(100.0));
    let end = Instant::now() + Duration::from_secs(10);
    let mut s = emu.snapshot();
    while Instant::now() < end
        && !(s.running && s.cycles > 0 && s.toggles.get(13).copied().unwrap_or(0) > 0)
    {
        std::thread::sleep(Duration::from_millis(5));
        s = emu.snapshot();
    }
    assert!(s.running && s.error.is_none(), "{:?}", s.error);
    assert!(s.cycles > 0);
    assert!(s.toggles[13] > 0, "D13 never toggled");
    let c = s.cycles;
    std::thread::sleep(Duration::from_millis(50));
    assert!(emu.snapshot().cycles > c);
}

#[cfg(unix)]
#[test]
fn upload_restarts_a_running_program() {
    let emu = EmulatorHandle::spawn();
    let hex = std::fs::read_to_string(repo("firmware/out/blink_uno.hex")).unwrap();
    upload_hex(&emu, &repo(""), "uno", &hex).unwrap();
    std::thread::sleep(Duration::from_millis(100));
    upload_hex(&emu, &repo(""), "uno", &hex).unwrap();
    std::thread::sleep(Duration::from_millis(100));
    let s = emu.snapshot();
    assert!(s.running && s.loaded);
}

#[cfg(unix)]
#[test]
fn failing_compile_fills_problems() {
    let body =
        "echo \"/x/t/t.ino:3:1: error: expected ';' before '}' token\" >&2; echo ' }' >&2; exit 1";
    let mut r = runner_with(fake_cli(CORE_OK, body), true);
    let notices = pump(&mut r);
    assert!(matches!(r.state, BuildState::Failed(_)), "{:?}", r.state);
    assert_eq!(
        notices,
        vec![Notice::Failure("expected ';' before '}' token".into())]
    );
    assert_eq!(r.diagnostics.len(), 1);
    assert_eq!(r.diagnostics[0].line, Some(3));
    assert_eq!(r.diagnostics[0].severity, Severity::Error);
    assert!(r.output.iter().any(|l| line_kind_is_error(l)));
}

fn line_kind_is_error(l: &str) -> bool {
    crate::ui::program::console::line_kind(l) == crate::ui::program::console::LineKind::Error
}

#[cfg(unix)]
#[test]
fn cancel_mid_compile() {
    let mut r = runner_with(fake_cli(CORE_OK, "exec sleep 30"), false);
    std::thread::sleep(Duration::from_millis(150));
    assert!(r.is_busy());
    let t = Instant::now();
    r.cancel();
    let notices = pump(&mut r);
    assert!(t.elapsed() < Duration::from_secs(10));
    assert_eq!(notices, vec![Notice::Cancelled]);
    assert!(matches!(r.state, BuildState::Cancelled));
}

#[cfg(unix)]
#[test]
fn core_missing_needs_setup() {
    let mut r = runner_with(fake_cli("{\"platforms\":[]}", "exit 1"), false);
    pump(&mut r);
    assert_eq!(
        r.setup_issue(),
        Some(SetupIssue::CoreMissing),
        "{:?}",
        r.state
    );
    assert!(crate::ui::program::setup_help::steps(SetupIssue::CoreMissing).len() >= 2);
    assert_eq!(
        crate::ui::program::setup_help::CORE_INSTALL_CMD,
        "arduino-cli core install arduino:avr"
    );
}

#[test]
fn missing_cli_does_not_panic() {
    let mut r = runner_with(PathBuf::from("/nonexistent/dir/arduino-cli"), false);
    pump(&mut r);
    assert!(
        matches!(r.state, BuildState::NeedsSetup(_) | BuildState::Failed(_)),
        "{:?}",
        r.state
    );
    assert!(!r.output.is_empty());
}

#[test]
fn cli_not_found_error_maps_to_setup_panel_state() {
    let mut r = started(true);
    let n = r.on_event(CompileEvent::Finished(Err(CompileError::CliNotFound)));
    assert!(matches!(n[0], Notice::Failure(_)));
    assert_eq!(r.setup_issue(), Some(SetupIssue::CliMissing));
    assert_eq!(setup_title(), "Arduino CLI not found");
}

fn setup_title() -> &'static str {
    crate::ui::program::setup_help::title(SetupIssue::CliMissing)
}

// ---- (i) the real CLI: compile only ----

#[test]
fn real_cli_verifies_blink_for_uno() {
    let Some(cli) = locate::find_cli().map(|l| l.path) else {
        eprintln!("SKIP: no arduino-cli found (set PINBOARD_ARDUINO_CLI)");
        return;
    };
    if locate::has_core(&cli, crate::toolchain::CORE_AVR) != Some(true) {
        eprintln!("SKIP: arduino:avr core not installed");
        return;
    }
    let text = std::fs::read_to_string(repo("firmware/blink/blink.ino")).unwrap();
    let sk = SketchSnapshot {
        name: "blink".into(),
        dir: None,
        files: vec![("blink.ino".into(), text)],
    };
    let mut r = BuildRunner {
        cli_override: Some(cli),
        ..Default::default()
    };
    assert!(r.start(build_job(&sk, "uno").unwrap(), false));
    pump(&mut r);
    assert!(
        matches!(r.state, BuildState::Succeeded(_)),
        "{:?}\n{:?}",
        r.state,
        r.output
    );
    assert!(
        r.output.iter().any(|l| l.starts_with("Sketch uses ")
            && l.contains("of program storage space. Maximum is 32256 bytes.")),
        "{:?}",
        r.output
    );
    assert!(r
        .output
        .iter()
        .any(|l| l.starts_with("Global variables use ")));
}

// ---- r2 fixes ----

fn with_cx<R>(board: &str, f: impl FnOnce(&mut UiCtx, &egui::Context) -> R) -> (R, EmulatorHandle) {
    let emu = EmulatorHandle::spawn();
    let snap = crate::emulator::Snapshot::default();
    let mut state = crate::state::AppState {
        board: board.to_string(),
        ..Default::default()
    };
    let mut log = crate::ui::serial::SerialLog::default();
    let dir = repo("");
    let ctx = egui::Context::default();
    let r = {
        let mut cx = UiCtx {
            state: &mut state,
            emu: &emu,
            snap: &snap,
            data_dir: &dir,
            serial_log: &mut log,
        };
        f(&mut cx, &ctx)
    };
    (r, emu)
}

#[test]
fn upload_is_skipped_when_board_changed_during_compile() {
    let hex = std::fs::read_to_string(repo("firmware/out/blink_uno.hex")).unwrap();
    let ((out, toast), emu) = with_cx("uno", |cx, ctx| {
        cx.state.program_ui.build.job_board = "uno".into();
        cx.state.board = "mega2560".into();
        handle_notice(cx, ctx, Notice::UploadReady(hex.clone()));
        (
            cx.state.program_ui.build.output.clone(),
            cx.state.toast.is_some(),
        )
    });
    assert!(out
        .iter()
        .any(|l| l == "error: board changed during compile, upload skipped"));
    assert!(toast);
    std::thread::sleep(Duration::from_millis(100));
    assert!(!emu.snapshot().loaded, "no Load may be sent");
    let (_, emu) = with_cx("uno", |cx, ctx| {
        cx.state.program_ui.build.job_board = "uno".into();
        handle_notice(cx, ctx, Notice::UploadReady(hex.clone()));
    });
    let end = Instant::now() + Duration::from_secs(5);
    while !emu.snapshot().loaded && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(emu.snapshot().loaded);
}

#[cfg(unix)]
#[test]
fn compile_events_drain_in_build_mode_without_the_program_toolbar() {
    use crate::state::Mode;
    let ctx = egui::Context::default();
    let mut app = crate::app::App::for_test();
    app.state.set_mode(Mode::Program);
    app.state.program_ui.build.cli_override = Some(fake_cli(CORE_OK, &copy_blink_body()));
    let job = build_job(&snapshot(), "uno").unwrap();
    assert!(app.state.program_ui.build.start(job, false));
    app.state.set_mode(Mode::Build);
    let end = Instant::now() + Duration::from_secs(60);
    while app.state.program_ui.build.is_busy() && Instant::now() < end {
        let _ = ctx.run(egui::RawInput::default(), |ctx| app.frame(ctx));
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(
        matches!(app.state.program_ui.build.state, BuildState::Succeeded(_)),
        "{:?}",
        app.state.program_ui.build.state
    );
}
