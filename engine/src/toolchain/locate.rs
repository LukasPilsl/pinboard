//! Find an `arduino-cli` binary and inspect its installed cores.

use std::ffi::OsString;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

pub const ENV_VAR: &str = "PINBOARD_ARDUINO_CLI";
const VERIFY_TIMEOUT: Duration = Duration::from_secs(5);
const MAX_CAPTURE: u64 = 4 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CliSource {
    Env,
    Bundled,
    Path,
    Ide,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CliLocation {
    pub path: PathBuf,
    pub version: String,
    pub source: CliSource,
}

/// Where to look; split out so tests can use fake directories.
#[derive(Debug, Clone, Default)]
pub struct SearchEnv {
    pub env_value: Option<OsString>,
    pub exe_dir: Option<PathBuf>,
    pub path_var: Option<OsString>,
    pub home: Option<PathBuf>,
    pub local_app_data: Option<PathBuf>,
}

impl SearchEnv {
    pub fn from_process() -> SearchEnv {
        SearchEnv {
            env_value: std::env::var_os(ENV_VAR),
            exe_dir: std::env::current_exe()
                .ok()
                .and_then(|p| p.parent().map(Path::to_path_buf)),
            path_var: std::env::var_os("PATH"),
            home: std::env::var_os("HOME")
                .or_else(|| std::env::var_os("USERPROFILE"))
                .map(PathBuf::from),
            local_app_data: std::env::var_os("LOCALAPPDATA").map(PathBuf::from),
        }
    }
}

fn exe_name() -> &'static str {
    if cfg!(windows) {
        "arduino-cli.exe"
    } else {
        "arduino-cli"
    }
}

/// Well-known IDE 2.x locations (best effort, see docs/toolchain.md).
fn ide_candidates(env: &SearchEnv) -> Vec<PathBuf> {
    let rel = ["resources", "app", "lib", "backend", "resources"];
    let mut v = Vec::new();
    if cfg!(target_os = "macos") {
        v.push(PathBuf::from(
            "/Applications/Arduino IDE.app/Contents/Resources/app/lib/backend/resources/arduino-cli",
        ));
    }
    if let Some(l) = &env.local_app_data {
        let mut p = l.join("Programs").join("Arduino IDE");
        p.extend(rel);
        v.push(p.join("arduino-cli.exe"));
    }
    for base in [
        "/opt/arduino-ide",
        "/opt/Arduino IDE",
        "/usr/share/arduino-ide",
    ] {
        let mut p = PathBuf::from(base);
        p.extend(rel);
        v.push(p.join("arduino-cli"));
    }
    if let Some(h) = &env.home {
        let mut p = h.join(".local").join("share").join("arduino-ide");
        p.extend(rel);
        v.push(p.join("arduino-cli"));
    }
    v
}

/// Search in the documented order and return the first working CLI.
pub fn find_cli() -> Option<CliLocation> {
    find_cli_in(&SearchEnv::from_process())
}

pub fn find_cli_in(env: &SearchEnv) -> Option<CliLocation> {
    let mut candidates: Vec<(PathBuf, CliSource)> = Vec::new();
    if let Some(v) = &env.env_value {
        if !v.is_empty() {
            candidates.push((PathBuf::from(v), CliSource::Env));
        }
    }
    if let Some(d) = &env.exe_dir {
        candidates.push((d.join(exe_name()), CliSource::Bundled));
    }
    if let Some(p) = &env.path_var {
        for dir in std::env::split_paths(p) {
            candidates.push((dir.join(exe_name()), CliSource::Path));
        }
    }
    for c in ide_candidates(env) {
        candidates.push((c, CliSource::Ide));
    }
    for (path, source) in candidates {
        if !path.is_file() {
            continue;
        }
        if let Some(version) = verify(&path) {
            return Some(CliLocation {
                path,
                version,
                source,
            });
        }
    }
    None
}

/// Run `<cli> version --format json` and return the version string.
pub fn verify(cli: &Path) -> Option<String> {
    let out = run_capture(cli, &["version", "--format", "json"], VERIFY_TIMEOUT)?;
    parse_version(&out)
}

pub fn parse_version(json: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    let s = v
        .get("VersionString")
        .or_else(|| v.get("version"))?
        .as_str()?;
    (!s.is_empty()).then(|| s.to_string())
}

/// Run a short, read-only CLI command and return stdout when it exits 0
/// within `timeout`. Output is capped at 4 MB.
pub fn run_capture(cli: &Path, args: &[&str], timeout: Duration) -> Option<String> {
    let mut child = Command::new(cli)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut stdout = child.stdout.take()?;
    let reader = std::thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = (&mut stdout).take(MAX_CAPTURE).read_to_end(&mut buf);
        buf
    });
    let deadline = Instant::now() + timeout;
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break Some(s),
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(10)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
        }
    };
    let buf = reader.join().ok()?;
    let status = status?;
    status
        .success()
        .then(|| String::from_utf8_lossy(&buf).into_owned())
}

/// Ids (`arduino:avr`) of installed platforms, via `core list --format json`.
pub fn installed_cores(cli: &Path) -> Option<Vec<String>> {
    let out = run_capture(
        cli,
        &["core", "list", "--format", "json"],
        Duration::from_secs(30),
    )?;
    parse_core_list(&out)
}

pub fn parse_core_list(json: &str) -> Option<Vec<String>> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    // 1.x: {"platforms": [...]}; older versions: a bare array.
    let list = v.get("platforms").unwrap_or(&v).as_array()?;
    Some(
        list.iter()
            .filter_map(|p| p.get("id").and_then(|i| i.as_str()))
            .map(str::to_string)
            .collect(),
    )
}

/// `Some(true)` when `id` (e.g. `arduino:avr`) is installed; `None` when the
/// CLI could not be queried.
pub fn has_core(cli: &Path, id: &str) -> Option<bool> {
    installed_cores(cli).map(|c| c.iter().any(|x| x == id))
}

/// The CLI's data directory (`directories.data`, holds `packages/`), from
/// `config dump --format json`.
pub fn data_dir(cli: &Path) -> Option<PathBuf> {
    let out = run_capture(cli, &["config", "dump", "--format", "json"], VERIFY_TIMEOUT)?;
    parse_data_dir(&out)
}

pub fn parse_data_dir(json: &str) -> Option<PathBuf> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    let d = v.get("directories")?.get("data")?.as_str()?;
    (!d.is_empty()).then(|| PathBuf::from(d))
}
