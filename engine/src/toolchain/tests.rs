//! Toolchain tests. Compile tests use the real `arduino-cli` when present and
//! skip (with a message) otherwise; the rest use fake CLI shell scripts.

use super::compile::*;
use super::diagnostics::{self, Severity};
use super::locate;
#[cfg(unix)]
use super::locate::{CliSource, SearchEnv};
use super::sketch;
use super::{FQBN_MEGA2560, FQBN_UNO};
use pinboard_core::board::Board;
use pinboard_core::cpu::Cpu;
use pinboard_core::hex;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
#[cfg(unix)]
use std::time::{Duration, Instant};

// Real outputs of arduino-cli 1.2.0 (German locale), paths shortened.
const OUT_OK: &str = "Der Sketch verwendet 464 Bytes (1%) des Programmspeicherplatzes. Das Maximum sind 32256 Bytes.\nGlobale Variablen verwenden 9 Bytes (0%) des dynamischen Speichers, 2039 Bytes für lokale Variablen verbleiben. Das Maximum sind 2048 Bytes.\n";
const OUT_SYNTAX: &str = "/work/bad/bad.ino: In function 'void setup()':\n/work/bad/bad.ino:3:1: error: expected ';' before '}' token\n }\n ^\n\n\u{1b}[92mVerwendete Plattform\u{1b}[0m \u{1b}[92mVersion\u{1b}[0m\narduino:avr 1.8.6\nFehler beim Build: exit status 1\n";
const OUT_NOLIB: &str = "/work/lib/lib.ino:1:10: fatal error: NoSuchLib.h: No such file or directory\n #include <NoSuchLib.h>\n          ^~~~~~~~~~~~~\ncompilation terminated.\n\nFehler beim Build: exit status 1\n";

fn tmp(prefix: &str) -> PathBuf {
    static N: AtomicU32 = AtomicU32::new(0);
    let d = std::env::temp_dir().join(format!(
        "pbtest-{prefix}-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::SeqCst)
    ));
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn repo(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(rel)
}

/// Write an executable fake CLI whose `compile` runs `compile_body`.
#[cfg(unix)]
fn fake_cli(compile_body: &str) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let p = tmp("fake").join("arduino-cli");
    let script = format!(
        "#!/bin/sh\ncase \"$1\" in\n version) echo '{{\"VersionString\":\"9.9.9\"}}';;\n core) echo '{{\"platforms\":[{{\"id\":\"arduino:avr\"}}]}}';;\n compile) {compile_body};;\nesac\n"
    );
    std::fs::write(&p, script).unwrap();
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
    p
}

/// Shell snippet: write a valid hex file into the `--output-dir` argument.
#[cfg(unix)]
const WRITE_HEX: &str = "while [ $# -gt 0 ]; do [ \"$1\" = --output-dir ] && o=\"$2\"; shift; done; echo ':00000001FF' > \"$o/t.ino.hex\"";

fn text_job(cli: &Path, body: &str) -> CompileJob {
    let mut j = CompileJob::new(
        SketchSource::Text {
            name: "t".into(),
            text: body.into(),
        },
        FQBN_UNO,
    );
    j.cli = Some(cli.to_path_buf());
    j
}

fn real_cli() -> Option<PathBuf> {
    let found = locate::find_cli();
    if found.is_none() {
        eprintln!("SKIP: no arduino-cli found (set PINBOARD_ARDUINO_CLI)");
    }
    found.map(|l| l.path)
}

// ---- diagnostics ----

#[test]
fn diag_syntax_error_fixture() {
    let d = diagnostics::parse(OUT_SYNTAX, Some(Path::new("/work/bad")));
    assert_eq!(d.len(), 1);
    assert_eq!(d[0].severity, Severity::Error);
    assert_eq!(d[0].file.as_deref(), Some("bad.ino"));
    assert_eq!((d[0].line, d[0].col), (Some(3), Some(1)));
    assert_eq!(d[0].message, "expected ';' before '}' token");
}

#[test]
fn diag_missing_library_fixture() {
    let d = diagnostics::parse(OUT_NOLIB, None);
    assert_eq!(d.len(), 1);
    assert_eq!(d[0].line, Some(1));
    assert_eq!(d[0].col, Some(10));
    assert!(d[0].message.starts_with("NoSuchLib.h: No such file"));
}

#[test]
fn diag_success_fixture_has_size_and_no_diagnostics() {
    assert!(diagnostics::parse(OUT_OK, None).is_empty());
    let s = diagnostics::parse_size(OUT_OK).unwrap();
    assert_eq!(
        (
            s.program_bytes,
            s.max_program_bytes,
            s.data_bytes,
            s.max_data_bytes
        ),
        (464, 32256, 9, 2048)
    );
    let en = "Sketch uses 928 bytes (2%) of program storage space. Maximum is 32256 bytes.\nGlobal variables use 9 bytes (0%) of dynamic memory, leaving 2039 bytes for local variables. Maximum is 2048 bytes.";
    assert_eq!(diagnostics::parse_size(en).unwrap().program_bytes, 928);
}

#[test]
fn diag_linker_warning_and_windows_paths() {
    let t = "C:\\Users\\a\\s\\s.ino:7:3: warning: unused variable 'x' [-Wunused-variable]\n/tmp/ccX.ltrans0.ltrans.o:(.text.setup+0x4): undefined reference to `foo()'\ncollect2: error: ld returned 1 exit status\n";
    let d = diagnostics::parse(t, Some(Path::new("C:\\Users\\a\\s")));
    assert_eq!(d[0].severity, Severity::Warning);
    assert_eq!(d[0].file.as_deref(), Some("s.ino"));
    assert_eq!(d[0].line, Some(7));
    assert!(d[1].message.starts_with("undefined reference to"));
    assert_eq!(d[1].line, None);
    assert_eq!(d[2].severity, Severity::Error);
    assert_eq!(d[2].file, None);
}

#[test]
fn diag_never_panics_on_garbage() {
    let t = "../../../etc/passwd:99999999999:1: error: x\n:::: error: \n: error: é\n\u{1b}[\n error: \n/..:1:2: note: ü\n";
    let _ = diagnostics::parse(t, Some(Path::new("/")));
    let _ = diagnostics::parse_size("(%) 1 2 3 99999999999999999999999 (%)");
}

// ---- locate ----

#[test]
fn parse_json_helpers() {
    assert_eq!(
        locate::parse_version(r#"{"VersionString":"1.2.0"}"#).as_deref(),
        Some("1.2.0")
    );
    assert_eq!(locate::parse_version("nope"), None);
    assert_eq!(
        locate::parse_core_list(r#"{"platforms":[{"id":"arduino:avr"}]}"#).unwrap(),
        vec!["arduino:avr"]
    );
    assert_eq!(
        locate::parse_core_list(r#"[{"id":"x:y"}]"#).unwrap(),
        vec!["x:y"]
    );
    assert_eq!(
        locate::parse_data_dir(r#"{"directories":{"data":"/d"}}"#),
        Some(PathBuf::from("/d"))
    );
}

#[cfg(unix)]
#[test]
fn locate_order_env_then_bundled_then_path() {
    let fake = fake_cli("exit 0");
    let dir = fake.parent().unwrap().to_path_buf();
    let env = SearchEnv {
        env_value: Some(fake.clone().into_os_string()),
        path_var: Some(dir.clone().into_os_string()),
        ..Default::default()
    };
    let l = locate::find_cli_in(&env).unwrap();
    assert_eq!((l.source, l.version.as_str()), (CliSource::Env, "9.9.9"));

    let env = SearchEnv {
        env_value: Some("/does/not/exist".into()),
        exe_dir: Some(dir.clone()),
        ..Default::default()
    };
    assert_eq!(
        locate::find_cli_in(&env).unwrap().source,
        CliSource::Bundled
    );

    let env = SearchEnv {
        path_var: Some(dir.into_os_string()),
        ..Default::default()
    };
    assert_eq!(locate::find_cli_in(&env).unwrap().source, CliSource::Path);
    assert_eq!(locate::has_core(&fake, "arduino:avr"), Some(true));
    assert_eq!(locate::has_core(&fake, "esp32:esp32"), Some(false));
}

#[cfg(unix)]
#[test]
fn locate_rejects_non_cli_binary() {
    let dir = tmp("notcli");
    let p = dir.join("arduino-cli");
    std::fs::write(&p, "#!/bin/sh\necho hello\n").unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(locate::verify(&p), None);
}

// ---- sketch helpers ----

#[test]
fn sketch_names_and_traversal() {
    for bad in [
        "",
        "..",
        "../x",
        "a/b",
        "a\\b",
        "-x",
        "a b",
        "é",
        "a.b",
        &"x".repeat(64),
    ] {
        assert!(sketch::sanitize_name(bad).is_err(), "{bad:?}");
    }
    assert_eq!(sketch::sanitize_name("My_sketch-2").unwrap(), "My_sketch-2");
    let root = tmp("sk");
    assert!(sketch::create_sketch(&root, "../evil", None).is_err());
    assert!(sketch::save_sketch(&root, "a/../b", "x").is_err());
    assert!(sketch::read_sketch(&root, "..").is_err());
}

#[test]
fn sketch_create_save_read_list() {
    let root = tmp("sk2");
    let p = sketch::create_sketch(&root, "blinky", None).unwrap();
    assert!(p.ends_with("blinky/blinky.ino"));
    assert_eq!(
        sketch::read_sketch(&root, "blinky").unwrap(),
        sketch::NEW_SKETCH_TEMPLATE
    );
    assert!(sketch::create_sketch(&root, "blinky", None).is_err());
    sketch::save_sketch(&root, "blinky", "// hi\n").unwrap();
    assert_eq!(sketch::read_sketch(&root, "blinky").unwrap(), "// hi\n");
    std::fs::create_dir_all(root.join("empty")).unwrap();
    let l = sketch::list_sketches(&root);
    assert_eq!(l.len(), 1);
    assert_eq!(l[0].name, "blinky");
    // No temp files left behind.
    let leftovers = std::fs::read_dir(root.join("blinky")).unwrap().count();
    assert_eq!(leftovers, 1);
}

#[test]
fn sketchbook_default_and_examples() {
    let d = sketch::sketchbook_dir_for(Path::new("/h"));
    assert!(d.ends_with("Arduino"));
    let ex = sketch::pinboard_examples(&repo("firmware"));
    assert!(ex.iter().any(|e| e.name == "blink"));
}

// ---- compile with fake CLI ----

#[cfg(unix)]
#[test]
fn fake_cli_success_and_core_missing() {
    let cli = fake_cli(&format!(
        "echo 'Sketch uses 10 bytes (1%) of x. Max 100 bytes.'; {WRITE_HEX}; exit 0"
    ));
    let r = compile(text_job(&cli, "void setup(){}")).wait().unwrap();
    assert!(r.success && r.hex_path.is_some());
    assert_eq!(r.sketch_size.unwrap().program_bytes, 10);
    let dir = r.out_dir.as_ref().unwrap().path();
    assert!(dir.is_dir());
    drop(r);
    assert!(!dir.exists());

    let mut j = text_job(&cli, "x");
    j.fqbn = "esp32:esp32:esp32".into();
    assert!(matches!(
        compile(j).wait(),
        Err(CompileError::CoreMissing { .. })
    ));
    let mut j = text_job(&cli, "x");
    j.fqbn = "bad fqbn".into();
    assert!(matches!(
        compile(j).wait(),
        Err(CompileError::InvalidJob(_))
    ));
}

#[cfg(unix)]
#[test]
fn fake_cli_cancel_within_one_second() {
    let pidfile = tmp("pid").join("pid");
    let cli = fake_cli(&format!(
        "echo started; echo $$ > {}; exec sleep 30",
        pidfile.display()
    ));
    let h = compile(text_job(&cli, "x"));
    // Wait for the first line so the child is running.
    let first = h.events.recv_timeout(Duration::from_secs(10)).unwrap();
    assert!(matches!(first, CompileEvent::Line(Stream::Stdout, _)));
    let t = Instant::now();
    h.cancel();
    assert_eq!(h.wait().unwrap_err(), CompileError::Cancelled);
    assert!(t.elapsed() < Duration::from_secs(1), "{:?}", t.elapsed());
    assert_dead(&pidfile);
}

#[cfg(unix)]
#[test]
fn fake_cli_timeout() {
    let pidfile = tmp("pid").join("pid");
    let cli = fake_cli(&format!("echo $$ > {}; exec sleep 30", pidfile.display()));
    let mut j = text_job(&cli, "x");
    j.timeout = Duration::from_millis(300);
    let t = Instant::now();
    assert_eq!(compile(j).wait().unwrap_err(), CompileError::Timeout);
    assert!(t.elapsed() < Duration::from_secs(3));
    assert_dead(&pidfile);
}

#[cfg(unix)]
#[test]
fn fake_cli_output_cap() {
    let pidfile = tmp("pid").join("pid");
    let cli = fake_cli(&format!(
        "echo $$ > {}; yes | head -c 200000; exec sleep 30",
        pidfile.display()
    ));
    let mut j = text_job(&cli, "x");
    j.max_output_bytes = 64 * 1024;
    let t = Instant::now();
    assert_eq!(compile(j).wait().unwrap_err(), CompileError::OutputTooLarge);
    assert!(t.elapsed() < Duration::from_secs(5));
    assert_dead(&pidfile);
}

#[cfg(unix)]
#[test]
fn fake_cli_drop_handle_kills_child() {
    let pidfile = tmp("pid").join("pid");
    let cli = fake_cli(&format!(
        "echo started; echo $$ > {}; exec sleep 30",
        pidfile.display()
    ));
    let h = compile(text_job(&cli, "x"));
    let _ = h.events.recv_timeout(Duration::from_secs(10)).unwrap();
    drop(h);
    assert_dead(&pidfile);
}

/// Poll up to 1 s (after the pidfile appears) for the pid to be gone.
#[cfg(unix)]
fn assert_dead(pidfile: &Path) {
    let start = Instant::now();
    let pid = loop {
        if let Ok(t) = std::fs::read_to_string(pidfile) {
            if !t.trim().is_empty() {
                break t.trim().to_string();
            }
        }
        assert!(start.elapsed() < Duration::from_secs(5), "no pidfile");
        std::thread::sleep(Duration::from_millis(10));
    };
    let t = Instant::now();
    loop {
        let alive = std::process::Command::new("kill")
            .args(["-0", &pid])
            .stderr(std::process::Stdio::null())
            .status()
            .unwrap()
            .success();
        if !alive {
            return;
        }
        assert!(
            t.elapsed() < Duration::from_secs(1),
            "child {pid} still alive"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[cfg(unix)]
#[test]
fn fake_cli_exit0_without_valid_hex_is_error() {
    let cli = fake_cli("exit 0");
    assert_eq!(
        compile(text_job(&cli, "x")).wait().unwrap_err(),
        CompileError::NoHex
    );
    let cli = fake_cli(
        "while [ $# -gt 0 ]; do [ \"$1\" = --output-dir ] && o=\"$2\"; shift; done; echo 'garbage' > \"$o/t.ino.hex\"; exit 0",
    );
    assert_eq!(
        compile(text_job(&cli, "x")).wait().unwrap_err(),
        CompileError::NoHex
    );
}

#[cfg(unix)]
#[test]
fn fake_cli_argv_and_extra_args_allowlist() {
    let argfile = tmp("argv").join("argv");
    let cli = fake_cli(&format!("echo \"$@\" > {}; {WRITE_HEX}", argfile.display()));
    let mut j = text_job(&cli, "x");
    j.extra_args = vec!["--warnings".into(), "all".into(), "-v".into()];
    let r = compile(j).wait().unwrap();
    let od = r.out_dir.as_ref().unwrap().path();
    let argv = std::fs::read_to_string(&argfile).unwrap();
    let argv = argv.trim();
    assert!(
        argv.starts_with("compile --no-color --fqbn arduino:avr:uno --build-path "),
        "{argv}"
    );
    assert!(
        argv.contains(&format!("--output-dir {}", od.display())),
        "{argv}"
    );
    assert!(argv.contains(" --warnings all -v -- "), "{argv}");
    assert!(argv.ends_with("/t/t.ino") || argv.ends_with("/t"), "{argv}");
    for ok in [
        "--warnings=all",
        "--clean",
        "--quiet",
        "--optimize-for-debug",
        "--verbose",
    ] {
        let mut j = text_job(&cli, "x");
        j.extra_args = vec![ok.into()];
        assert!(compile(j).wait().is_ok(), "{ok}");
    }
    let _ = std::fs::remove_file(&argfile);
    for bad in [
        vec!["--upload"],
        vec!["-u"],
        vec!["--port", "x"],
        vec!["-p", "x"],
        vec!["--programmer", "x"],
        vec!["-P", "x"],
        vec!["--config-file", "x"],
        vec!["--profile", "x"],
        vec!["--library", "x"],
        vec!["--build-property", "a=b"],
        vec!["--build-path", "/x"],
        vec!["--output-dir", "/x"],
        vec!["--export-binaries"],
        vec!["--warnings"],
        vec!["--warnings", "bogus"],
        vec!["--warnings=bogus"],
        vec!["-v", "--upload"],
    ] {
        let mut j = text_job(&cli, "x");
        j.extra_args = bad.iter().map(|s| s.to_string()).collect();
        assert!(
            matches!(compile(j).wait(), Err(CompileError::InvalidJob(_))),
            "{bad:?}"
        );
    }
    assert!(!argfile.exists(), "rejected args reached the CLI");
    let mut j = CompileJob::new(SketchSource::Dir(PathBuf::from("-evil/-evil")), FQBN_UNO);
    j.cli = Some(cli);
    assert!(matches!(
        compile(j).wait(),
        Err(CompileError::InvalidJob(_))
    ));
}

#[cfg(unix)]
#[test]
fn private_dir_never_reuses_planted_names() {
    let base = tmp("priv");
    let a = create_private_dir(&base, "x").unwrap();
    let b = create_private_dir(&base, "x").unwrap();
    assert_ne!(a, b);
    use std::os::unix::fs::PermissionsExt;
    assert_eq!(
        std::fs::metadata(&a).unwrap().permissions().mode() & 0o777,
        0o700
    );
    // A planted symlink with an arbitrary name is never entered.
    let target = tmp("priv-target");
    let link = base.join("y-planted");
    std::os::unix::fs::symlink(&target, &link).unwrap();
    assert!(std::fs::create_dir(&link).is_err());
    let c = create_private_dir(&base, "y").unwrap();
    assert!(!c.is_symlink() && std::fs::read_dir(&target).unwrap().count() == 0);
}

#[test]
fn sketch_rejects_windows_reserved_names() {
    for bad in [
        "CON", "con", "Prn", "aux", "NUL", "COM1", "com9", "LPT3", "con.txt", "nul.",
    ] {
        assert!(sketch::sanitize_name(bad).is_err(), "{bad}");
    }
    for ok in ["COM0", "COM10", "console", "lpt"] {
        assert!(sketch::sanitize_name(ok).is_ok(), "{ok}");
    }
}

#[cfg(unix)]
#[test]
fn fake_cli_path_traversal_output_does_not_panic() {
    let cli = fake_cli(
        "echo '../../../../etc/passwd:1:1: error: boom'; echo '/..:0:0: warning: x'; exit 1",
    );
    let r = compile(text_job(&cli, "x")).wait().unwrap();
    assert!(!r.success);
    assert_eq!(r.diagnostics.len(), 2);
}

// ---- compile with the real CLI ----

fn board(dir: &str) -> Board {
    Board::load(repo("boards").join(dir).join("board.toml")).unwrap()
}

fn compile_blink_and_run(fqbn: &str, board_dir: &str) {
    let Some(cli) = real_cli() else { return };
    let mut job = CompileJob::new(SketchSource::Dir(repo("firmware/blink")), fqbn);
    job.cli = Some(cli);
    let r = compile(job).wait().expect("compile");
    assert!(r.success, "{}", r.raw_output);
    let hex_path = r.hex_path.clone().expect("hex path");
    assert!(hex_path.is_file());
    assert!(!hex_path.to_string_lossy().contains("with_bootloader"));
    let size = r.sketch_size.expect("size info");
    assert!(size.program_bytes > 100 && size.program_bytes < size.max_program_bytes);
    assert!(size.max_data_bytes >= 2048);
    let image = hex::load(r.hex_text.as_ref().expect("hex text")).unwrap();
    let mut cpu = Cpu::new(&board(board_dir)).unwrap();
    cpu.load_flash(&image).unwrap();
    cpu.run_cycles(200_000).unwrap();
    let dir = r.out_dir.as_ref().unwrap().path();
    drop(r);
    assert!(!dir.exists(), "out dir leaked");
}

#[test]
fn real_compile_blink_uno() {
    compile_blink_and_run(FQBN_UNO, "uno");
}

#[test]
fn real_compile_blink_mega2560() {
    compile_blink_and_run(FQBN_MEGA2560, "mega2560");
}

#[test]
fn real_compile_syntax_error_has_diagnostic() {
    let Some(cli) = real_cli() else { return };
    let src = "void setup() {\n  pinMode(13, OUTPUT)\n}\nvoid loop() {}\n";
    let mut job = CompileJob::new(
        SketchSource::Text {
            name: "bad".into(),
            text: src.into(),
        },
        FQBN_UNO,
    );
    job.cli = Some(cli);
    let r = compile(job).wait().unwrap();
    assert!(!r.success && r.hex_path.is_none());
    let d = r
        .diagnostics
        .iter()
        .find(|d| d.severity == Severity::Error)
        .expect("error diagnostic");
    assert_eq!(d.file.as_deref(), Some("bad.ino"));
    assert_eq!((d.line, d.col), (Some(3), Some(1)));
    assert!(d.message.contains("expected ';'"), "{}", d.message);
}
