//! Run `arduino-cli compile` as a child process with streaming output,
//! cancel, timeout and an output cap.

use super::diagnostics::{self, Diagnostic, SizeInfo};
use super::{locate, sketch};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(5 * 60);
pub const DEFAULT_MAX_OUTPUT: usize = 8 * 1024 * 1024;
const MAX_LINE: usize = 64 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SketchSource {
    /// An existing sketch folder (`<dir>/<dir name>.ino`).
    Dir(PathBuf),
    /// In-memory text, written to a temp sketch folder named `name`.
    Text { name: String, text: String },
}

#[derive(Debug, Clone)]
pub struct CompileJob {
    pub source: SketchSource,
    pub fqbn: String,
    /// Extra `compile` flags, e.g. `--warnings all`, `-v`, `--clean`.
    pub extra_args: Vec<String>,
    /// CLI to use; `None` runs `locate::find_cli()`.
    pub cli: Option<PathBuf>,
    /// Passed as `--config-dir` when set.
    pub config_dir: Option<PathBuf>,
    pub timeout: Duration,
    pub max_output_bytes: usize,
    /// Verify the core is installed first (`core list`).
    pub check_core: bool,
}

impl CompileJob {
    pub fn new(source: SketchSource, fqbn: &str) -> CompileJob {
        CompileJob {
            source,
            fqbn: fqbn.to_string(),
            extra_args: Vec::new(),
            cli: None,
            config_dir: None,
            timeout: DEFAULT_TIMEOUT,
            max_output_bytes: DEFAULT_MAX_OUTPUT,
            check_core: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stream {
    Stdout,
    Stderr,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CompileError {
    CliNotFound,
    CoreMissing {
        fqbn: String,
    },
    InvalidJob(String),
    Cancelled,
    Timeout,
    OutputTooLarge,
    /// The CLI exited 0 but produced no valid `*.ino.hex`.
    NoHex,
    Io(String),
}

impl std::fmt::Display for CompileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CompileError::CliNotFound => write!(
                f,
                "arduino-cli not found. Install the Arduino IDE 2.x or set PINBOARD_ARDUINO_CLI."
            ),
            CompileError::CoreMissing { fqbn } => write!(
                f,
                "The board package for {fqbn} is not installed. Install it with the Arduino IDE \
                 Boards Manager (\"Arduino AVR Boards\") and try again."
            ),
            CompileError::InvalidJob(m) => write!(f, "invalid compile request: {m}"),
            CompileError::Cancelled => write!(f, "compilation cancelled"),
            CompileError::Timeout => write!(f, "compilation timed out"),
            CompileError::OutputTooLarge => write!(f, "compiler output exceeded the size limit"),
            CompileError::NoHex => write!(f, "compile produced no valid hex"),
            CompileError::Io(m) => write!(f, "{m}"),
        }
    }
}

impl std::error::Error for CompileError {}

/// Guard owning the temp build directory that holds the hex. Dropping it
/// removes the directory; `keep` opts out and returns the output folder.
#[derive(Debug)]
pub struct OutDir {
    work: Option<PathBuf>,
}

impl OutDir {
    /// The folder containing the build outputs.
    pub fn path(&self) -> PathBuf {
        self.work
            .as_ref()
            .map(|w| w.join("out"))
            .unwrap_or_default()
    }

    /// Keep the files on disk; the caller becomes responsible for removal.
    pub fn keep(mut self) -> PathBuf {
        let p = self.path();
        self.work = None;
        p
    }
}

impl Drop for OutDir {
    fn drop(&mut self) {
        if let Some(w) = self.work.take() {
            let _ = std::fs::remove_dir_all(w);
        }
    }
}

#[derive(Debug)]
pub struct CompileResult {
    pub success: bool,
    /// `*.ino.hex` (without bootloader) in the output dir, kept on disk.
    pub hex_path: Option<PathBuf>,
    pub hex_text: Option<String>,
    /// Owns the directory of `hex_path`; removed when dropped.
    pub out_dir: Option<OutDir>,
    pub sketch_size: Option<SizeInfo>,
    pub diagnostics: Vec<Diagnostic>,
    pub raw_output: String,
    pub duration: Duration,
}

#[derive(Debug)]
pub enum CompileEvent {
    Line(Stream, String),
    Finished(Result<CompileResult, CompileError>),
}

pub struct CompileHandle {
    pub events: Receiver<CompileEvent>,
    cancel: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl CompileHandle {
    /// Ask the worker to kill the child; `Finished(Err(Cancelled))` follows.
    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::SeqCst);
    }

    /// Block until finished, discarding line events.
    pub fn wait(mut self) -> Result<CompileResult, CompileError> {
        let mut result = Err(CompileError::Io("compile thread ended unexpectedly".into()));
        while let Ok(ev) = self.events.recv() {
            if let CompileEvent::Finished(r) = ev {
                result = r;
                break;
            }
        }
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
        result
    }
}

impl Drop for CompileHandle {
    fn drop(&mut self) {
        // Dropping an unfinished handle must not leave a compiler running.
        self.cancel.store(true, Ordering::SeqCst);
    }
}

/// Start a compile on a background thread and return immediately.
pub fn compile(job: CompileJob) -> CompileHandle {
    let (tx, rx) = mpsc::channel();
    let cancel = Arc::new(AtomicBool::new(false));
    let c2 = cancel.clone();
    let thread = std::thread::spawn(move || {
        let r = run(&job, &tx, &c2);
        let _ = tx.send(CompileEvent::Finished(r));
    });
    CompileHandle {
        events: rx,
        cancel,
        thread: Some(thread),
    }
}

/// Create a fresh private directory `<tmp>/<prefix>-...`. Uses `create_dir`
/// (fails if the name exists, even as a symlink) and retries with new names.
pub(crate) fn create_private_dir(base: &Path, prefix: &str) -> std::io::Result<PathBuf> {
    use std::hash::{Hash, Hasher};
    use std::sync::atomic::AtomicU32;
    static N: AtomicU32 = AtomicU32::new(0);
    let mut last = None;
    for _ in 0..16 {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let mut h = std::collections::hash_map::DefaultHasher::new();
        std::thread::current().id().hash(&mut h);
        nanos.hash(&mut h);
        let path = base.join(format!(
            "{prefix}-{}-{}-{nanos:x}-{:x}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed),
            h.finish() as u32
        ));
        match std::fs::create_dir(&path) {
            Ok(()) => {
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o700))?;
                }
                return Ok(path);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => last = Some(e),
            Err(e) => return Err(e),
        }
    }
    Err(last.unwrap_or_else(|| std::io::Error::other("cannot create work dir")))
}

const BOOL_FLAGS: &[&str] = &[
    "-v",
    "--verbose",
    "--clean",
    "--optimize-for-debug",
    "--quiet",
];
const WARNING_LEVELS: &[&str] = &["none", "default", "more", "all"];

/// Allowlist for `CompileJob::extra_args`.
pub(crate) fn validate_extra_args(args: &[String]) -> Result<(), CompileError> {
    let bad = |a: &str| CompileError::InvalidJob(format!("compile flag not allowed: {a:?}"));
    let mut i = 0;
    while i < args.len() {
        let a = args[i].as_str();
        if BOOL_FLAGS.contains(&a) {
        } else if a == "--warnings" {
            i += 1;
            if !args
                .get(i)
                .is_some_and(|v| WARNING_LEVELS.contains(&v.as_str()))
            {
                return Err(bad(a));
            }
        } else if !a
            .strip_prefix("--warnings=")
            .is_some_and(|v| WARNING_LEVELS.contains(&v))
        {
            return Err(bad(a));
        }
        i += 1;
    }
    Ok(())
}

fn valid_fqbn(f: &str) -> bool {
    !f.is_empty()
        && f.split(':').count() >= 3
        && f.chars()
            .all(|c| c.is_ascii_alphanumeric() || ":=,._-".contains(c))
}

fn io_err(e: std::io::Error) -> CompileError {
    CompileError::Io(e.to_string())
}

fn run(
    job: &CompileJob,
    tx: &Sender<CompileEvent>,
    cancel: &AtomicBool,
) -> Result<CompileResult, CompileError> {
    let started = Instant::now();
    if !valid_fqbn(&job.fqbn) {
        return Err(CompileError::InvalidJob(format!("bad FQBN {:?}", job.fqbn)));
    }
    let cli = match &job.cli {
        Some(p) => p.clone(),
        None => locate::find_cli().ok_or(CompileError::CliNotFound)?.path,
    };
    if job.check_core {
        let core: Vec<&str> = job.fqbn.split(':').take(2).collect();
        if locate::has_core(&cli, &core.join(":")) == Some(false) {
            return Err(CompileError::CoreMissing {
                fqbn: job.fqbn.clone(),
            });
        }
    }

    validate_extra_args(&job.extra_args)?;
    if let SketchSource::Dir(d) = &job.source {
        if d.to_string_lossy().starts_with('-') {
            return Err(CompileError::InvalidJob(
                "sketch path starts with '-'".into(),
            ));
        }
    }
    let work = create_private_dir(&std::env::temp_dir(), "pinboard-build").map_err(io_err)?;
    let out_dir = work.join("out");
    let build_dir = work.join("build");
    if let Err(e) = std::fs::create_dir(&out_dir) {
        let _ = std::fs::remove_dir_all(&work);
        return Err(io_err(e));
    }
    let mut temp_sketch = false;
    let sketch_dir = match &job.source {
        SketchSource::Dir(d) => {
            let name = d.file_name().and_then(|n| n.to_str()).unwrap_or_default();
            if !d.join(format!("{name}.ino")).is_file() {
                let _ = std::fs::remove_dir_all(&work);
                return Err(CompileError::InvalidJob(format!(
                    "{} is not a sketch folder (expected <name>/<name>.ino)",
                    d.display()
                )));
            }
            d.clone()
        }
        SketchSource::Text { name, text } => {
            let n =
                sketch::sanitize_name(name).map_err(|e| CompileError::InvalidJob(e.to_string()))?;
            let dir = work.join("sketch").join(&n);
            if let Err(e) = sketch::write_atomic(&dir.join(format!("{n}.ino")), text) {
                let _ = std::fs::remove_dir_all(&work);
                return Err(io_err(e));
            }
            temp_sketch = true;
            dir
        }
    };

    let mut cmd = Command::new(&cli);
    cmd.arg("compile")
        .arg("--no-color")
        .args(["--fqbn", &job.fqbn])
        .arg("--build-path")
        .arg(&build_dir)
        .arg("--output-dir")
        .arg(&out_dir);
    if let Some(c) = &job.config_dir {
        cmd.arg("--config-dir").arg(c);
    }
    cmd.args(&job.extra_args)
        .arg("--")
        .arg(&sketch_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let outcome = supervise(cmd, job, tx, cancel);
    let _ = std::fs::remove_dir_all(&build_dir);
    let (status_ok, raw) = match outcome {
        Ok(v) => v,
        Err(e) => {
            let _ = std::fs::remove_dir_all(&work);
            return Err(e);
        }
    };

    let diagnostics = diagnostics::parse(&raw, Some(&sketch_dir));
    let sketch_size = diagnostics::parse_size(&raw);
    if temp_sketch {
        let _ = std::fs::remove_dir_all(work.join("sketch"));
    }
    if !status_ok {
        let _ = std::fs::remove_dir_all(&work);
        return Ok(CompileResult {
            success: false,
            hex_path: None,
            hex_text: None,
            out_dir: None,
            sketch_size,
            diagnostics,
            raw_output: raw,
            duration: started.elapsed(),
        });
    }
    // From here the guard owns `work` and removes it on every early return.
    let guard = OutDir { work: Some(work) };
    let hex_path = find_hex(&out_dir).ok_or(CompileError::NoHex)?;
    let hex_text = std::fs::read_to_string(&hex_path).map_err(|_| CompileError::NoHex)?;
    pinboard_core::hex::load(&hex_text).map_err(|_| CompileError::NoHex)?;
    Ok(CompileResult {
        success: true,
        hex_path: Some(hex_path),
        hex_text: Some(hex_text),
        out_dir: Some(guard),
        sketch_size,
        diagnostics,
        raw_output: raw,
        duration: started.elapsed(),
    })
}

/// `<name>.ino.hex`, never the `.with_bootloader.hex` variant.
pub fn find_hex(out_dir: &Path) -> Option<PathBuf> {
    let mut found: Vec<PathBuf> = std::fs::read_dir(out_dir)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.ends_with(".ino.hex") && !n.contains("with_bootloader"))
        })
        .collect();
    found.sort();
    found.into_iter().next()
}

fn spawn_reader<R: Read + Send + 'static>(
    mut r: R,
    stream: Stream,
    tx: Sender<(Stream, String)>,
    counted: Arc<AtomicUsize>,
    cap: usize,
) -> JoinHandle<()> {
    std::thread::spawn(move || {
        let mut buf = [0u8; 8192];
        let mut line: Vec<u8> = Vec::new();
        let emit = |bytes: &[u8]| {
            let s = String::from_utf8_lossy(bytes);
            tx.send((stream, s.trim_end_matches('\r').to_string()))
                .is_ok()
        };
        loop {
            let n = match r.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => n,
            };
            let total = counted.fetch_add(n, Ordering::SeqCst) + n;
            for &b in &buf[..n] {
                if b == b'\n' || line.len() >= MAX_LINE {
                    if !emit(&line) {
                        return;
                    }
                    line.clear();
                    if b == b'\n' {
                        continue;
                    }
                }
                line.push(b);
            }
            if total > cap {
                return;
            }
        }
        if !line.is_empty() {
            emit(&line);
        }
    })
}

/// Run the child to completion. Returns (exit success, raw output).
fn supervise(
    mut cmd: Command,
    job: &CompileJob,
    events: &Sender<CompileEvent>,
    cancel: &AtomicBool,
) -> Result<(bool, String), CompileError> {
    let mut child = cmd.spawn().map_err(io_err)?;
    let (ltx, lrx) = mpsc::channel();
    let counted = Arc::new(AtomicUsize::new(0));
    let cap = job.max_output_bytes;
    if let Some(o) = child.stdout.take() {
        spawn_reader(o, Stream::Stdout, ltx.clone(), counted.clone(), cap);
    }
    if let Some(e) = child.stderr.take() {
        spawn_reader(e, Stream::Stderr, ltx.clone(), counted.clone(), cap);
    }
    drop(ltx);

    let deadline = Instant::now() + job.timeout;
    let mut raw = String::new();
    let take = |item: (Stream, String), raw: &mut String| {
        raw.push_str(&item.1);
        raw.push('\n');
        let _ = events.send(CompileEvent::Line(item.0, item.1));
    };
    let kill = |child: &mut std::process::Child| {
        let _ = child.kill();
        let _ = child.wait();
    };
    let mut disconnected = false;
    loop {
        match lrx.recv_timeout(Duration::from_millis(10)) {
            Ok(item) => take(item, &mut raw),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => {
                disconnected = true;
                std::thread::sleep(Duration::from_millis(10));
            }
        }
        if cancel.load(Ordering::SeqCst) {
            kill(&mut child);
            return Err(CompileError::Cancelled);
        }
        if counted.load(Ordering::SeqCst) > cap {
            kill(&mut child);
            return Err(CompileError::OutputTooLarge);
        }
        if Instant::now() >= deadline {
            kill(&mut child);
            return Err(CompileError::Timeout);
        }
        if let Some(status) = child.try_wait().map_err(io_err)? {
            // Drain what is left; a grandchild holding the pipe must not hang us.
            let end = Instant::now() + Duration::from_millis(500);
            while !disconnected && Instant::now() < end {
                match lrx.recv_timeout(Duration::from_millis(20)) {
                    Ok(item) => take(item, &mut raw),
                    Err(RecvTimeoutError::Timeout) => {}
                    Err(RecvTimeoutError::Disconnected) => break,
                }
            }
            return Ok((status.success(), raw));
        }
    }
}
