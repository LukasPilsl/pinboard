//! Virtual serial port for the Arduino IDE (Roadmap Phases 5 and 6).
//!
//! macOS/Linux: a pty pair; the master stays in a backend thread, the slave path is published
//! through a port file that the user-level `pinboard-discovery` platform (installed into the
//! sketchbook `hardware/` folder by an explicit Install step) lists with Arduino USB IDs.
//! Bytes from the port go through the bootloader [`Router`]: normal traffic to USART0,
//! STK500 sync switches to the bootloader responder which programs the emulated flash.
//! Windows: stub, needs com0com (see docs/serial-ports.md).
use crate::state::Backend;
use pinboard_discovery::state::{self as pstate, Board as DBoard};
#[cfg(unix)]
use pinboard_engine::bootloader::{Protocol, Router};
use pinboard_engine::emulator::Command;
use serde::Serialize;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender};
use std::sync::Mutex;
use tauri::State;

/// Where everything is read and written. Tests point all of it at temp dirs.
/// The sidecar shipped with the app: next to the executable (Tauri puts `externalBin` there,
/// also in `tauri dev`), in the macOS `Resources` dir, or the staged copy from the build script.
fn find_bundled_discovery() -> Option<PathBuf> {
    let name = if cfg!(windows) {
        "pinboard-discovery.exe"
    } else {
        "pinboard-discovery"
    };
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    let mut c = vec![dir.join(name), dir.join("../Resources").join(name)];
    // Build-machine path: only for dev/test runs, never baked into a release app.
    #[cfg(debug_assertions)]
    c.push(PathBuf::from(format!(
        "{}/binaries/pinboard-discovery-{}",
        env!("CARGO_MANIFEST_DIR"),
        env!("PINBOARD_TARGET")
    )));
    c.into_iter().find(|p| p.is_file())
}

/// The monitor sidecar sits beside the discovery one under the same naming scheme
/// (`pinboard-discovery[-<triple>]` -> `pinboard-monitor[-<triple>]`).
fn monitor_for(discovery: &std::path::Path) -> PathBuf {
    let name = discovery
        .file_name()
        .map(|n| n.to_string_lossy().replacen("discovery", "monitor", 1))
        .unwrap_or_default();
    discovery.with_file_name(name)
}

#[derive(Debug, Clone)]
pub struct SerialConfig {
    /// Arduino sketchbook (contains `hardware/`). `PINBOARD_SKETCHBOOK` overrides.
    pub sketchbook: Option<PathBuf>,
    /// Port state dir read by the discovery tool.
    pub ports_dir: Option<PathBuf>,
    /// The compiled `pinboard-discovery` executable to install.
    pub discovery_bin: Option<PathBuf>,
    /// Opt-in, default off: advertise Arduino's USB vendor/product IDs on the virtual port so
    /// the Arduino IDE auto-selects the board. Persisted in `<ports_dir>/settings`.
    pub identify_as_arduino: bool,
}

/// Name of the persisted app setting inside the ports dir. No `.json` extension, so the
/// discovery tool (which only reads `*.json` port files) never mistakes it for a port.
pub const SETTINGS_FILE: &str = "settings";

/// Reads the persisted `identify_as_arduino`; anything unreadable or not a literal `true` is off.
pub fn load_identify(ports_dir: Option<&std::path::Path>) -> bool {
    let Some(d) = ports_dir else { return false };
    std::fs::read_to_string(d.join(SETTINGS_FILE))
        .ok()
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
        .and_then(|v| v.get("identify_as_arduino").and_then(|b| b.as_bool()))
        == Some(true)
}

fn save_identify(ports_dir: Option<&std::path::Path>, on: bool) -> std::io::Result<()> {
    let Some(d) = ports_dir else { return Ok(()) };
    std::fs::create_dir_all(d)?;
    let tmp = d.join(".settings.tmp");
    std::fs::write(
        &tmp,
        serde_json::json!({ "identify_as_arduino": on }).to_string(),
    )?;
    std::fs::rename(tmp, d.join(SETTINGS_FILE))
}

/// Drops a trailing YAML comment: a `#` at the start of the text or after whitespace.
fn strip_comment(s: &str) -> &str {
    let mut prev_ws = true;
    for (i, c) in s.char_indices() {
        if c == '#' && prev_ws {
            return &s[..i];
        }
        prev_ws = c.is_whitespace();
    }
    s
}

/// One YAML scalar after `key:`. A quoted value is taken up to its closing quote (a doubled
/// `''` is one `'` in single quotes), so `#` inside it is kept and anything after it is a
/// comment. An unquoted value stops at a ` #` comment. Unterminated quotes give "".
fn yaml_scalar(raw: &str) -> String {
    let s = raw.trim_start();
    match s.chars().next() {
        Some(q @ ('"' | '\'')) => {
            let body = &s[1..];
            let mut out = String::new();
            let mut it = body.char_indices();
            while let Some((i, c)) = it.next() {
                if c == q {
                    if q == '\'' && body[i + 1..].starts_with('\'') {
                        out.push('\'');
                        it.next();
                        continue;
                    }
                    return out;
                }
                out.push(c);
            }
            String::new()
        }
        _ => strip_comment(s).trim().to_string(),
    }
}

/// `directories.user` from the Arduino IDE 2.x config (`<home>/.arduinoIDE/arduino-cli.yaml`).
/// Minimal line scan, no YAML dependency: the `user:` key indented under a top-level
/// `directories:` block. The value may be quoted or unquoted, may carry a trailing comment,
/// and a leading `~/` (or a lone `~`) expands to `home`. `~user` paths are not expanded and
/// fall back to the default (None).
fn ide_sketchbook(home: &std::path::Path) -> Option<PathBuf> {
    let text = std::fs::read_to_string(home.join(".arduinoIDE/arduino-cli.yaml")).ok()?;
    let mut in_dirs = false;
    for line in text.lines() {
        if line.trim().is_empty() || line.trim_start().starts_with('#') {
            continue;
        }
        if !line.starts_with([' ', '\t']) {
            in_dirs = strip_comment(line).trim_end() == "directories:";
            continue;
        }
        if in_dirs {
            if let Some(rest) = line.trim().strip_prefix("user:") {
                let v = yaml_scalar(rest);
                if v.is_empty() {
                    return None;
                }
                if v == "~" {
                    return Some(home.to_path_buf());
                }
                if let Some(sub) = v.strip_prefix("~/") {
                    return Some(home.join(sub));
                }
                if v.starts_with('~') {
                    return None;
                }
                return Some(PathBuf::from(v));
            }
        }
    }
    None
}

/// Arduino sketchbook: `PINBOARD_SKETCHBOOK` > the IDE's configured folder > OS default
/// (Linux `~/Arduino`; macOS and Windows `~/Documents/Arduino`).
fn resolve_sketchbook(
    override_dir: Option<&str>,
    home: Option<&str>,
    linux: bool,
) -> Option<PathBuf> {
    if let Some(o) = override_dir {
        return Some(PathBuf::from(o));
    }
    let home = PathBuf::from(home?);
    Some(ide_sketchbook(&home).unwrap_or_else(|| {
        if linux {
            home.join("Arduino")
        } else {
            home.join("Documents/Arduino")
        }
    }))
}

impl SerialConfig {
    pub fn from_env() -> Self {
        let env = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
        let home = env("HOME").or_else(|| env("USERPROFILE"));
        let sketchbook = resolve_sketchbook(
            env("PINBOARD_SKETCHBOOK").as_deref(),
            home.as_deref(),
            cfg!(target_os = "linux"),
        );
        let ports_dir = pstate::default_dir(
            env("PINBOARD_PORTS_DIR").as_deref(),
            env("XDG_CONFIG_HOME").as_deref(),
            env("APPDATA").as_deref(),
            home.as_deref(),
        );
        let discovery_bin = env("PINBOARD_DISCOVERY_BIN")
            .map(PathBuf::from)
            .or_else(find_bundled_discovery);
        let identify_as_arduino = load_identify(ports_dir.as_deref());
        SerialConfig {
            sketchbook,
            ports_dir,
            discovery_bin,
            identify_as_arduino,
        }
    }
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct SerialStatus {
    /// `unsupported` (Windows: needs com0com), `blocked` (Program mode owns the board),
    /// `exposed` (port live), `installed`, `needs_update` (platform without the monitor
    /// helper), `not_installed`.
    pub state: String,
    pub installed: bool,
    pub port: Option<String>,
    pub sketchbook: Option<String>,
    pub board: Option<String>,
    /// `none` (start screen), `scratch` (unsaved project) or `saved`.
    pub project: String,
    pub message: String,
    /// Opt-in (default off): the port advertises Arduino's USB IDs so the IDE picks the board.
    pub identify_as_arduino: bool,
}

/// Live port: the thread owns the pty master.
pub struct PortHost {
    pub path: String,
    id: String,
    board: DBoard,
    ports_dir: Option<PathBuf>,
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl PortHost {
    /// Rewrites the port file so the running discovery tool re-adds the port with or without
    /// Arduino's USB IDs.
    fn set_identify(&self, on: bool) -> std::io::Result<()> {
        match &self.ports_dir {
            Some(d) => {
                pstate::write_port(d, &self.id, &self.path, self.board, std::process::id(), on)
            }
            None => Ok(()),
        }
    }
}

impl Drop for PortHost {
    fn drop(&mut self) {
        self.stop.store(true, std::sync::atomic::Ordering::SeqCst);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
        if let Some(d) = &self.ports_dir {
            let _ = pstate::remove_port(d, &self.id);
        }
    }
}

pub(crate) struct SerialState {
    pub cfg: SerialConfig,
    pub host: Option<PortHost>,
    pub blocked: bool,
}

impl SerialState {
    pub fn new() -> Self {
        SerialState {
            cfg: SerialConfig::from_env(),
            host: None,
            blocked: false,
        }
    }
}

#[cfg(unix)]
mod pty {
    use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};

    pub struct Pty {
        pub master: OwnedFd,
        /// Kept open so the master never sees a hangup while no client is connected.
        pub _keeper: OwnedFd,
        pub path: String,
    }

    pub fn open() -> std::io::Result<Pty> {
        use std::ffi::CStr;
        // SAFETY: plain libc pty calls; fds are wrapped in OwnedFd right away.
        unsafe {
            let m = libc::posix_openpt(libc::O_RDWR | libc::O_NOCTTY);
            if m < 0 {
                return Err(std::io::Error::last_os_error());
            }
            let master = OwnedFd::from_raw_fd(m);
            if libc::grantpt(m) != 0 || libc::unlockpt(m) != 0 {
                return Err(std::io::Error::last_os_error());
            }
            static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
            let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
            let p = libc::ptsname(m);
            if p.is_null() {
                return Err(std::io::Error::last_os_error());
            }
            let path = CStr::from_ptr(p).to_string_lossy().into_owned();
            let s = libc::open(p, libc::O_RDWR | libc::O_NOCTTY);
            if s < 0 {
                return Err(std::io::Error::last_os_error());
            }
            let keeper = OwnedFd::from_raw_fd(s);
            let mut t: libc::termios = std::mem::zeroed();
            if libc::tcgetattr(s, &mut t) == 0 {
                libc::cfmakeraw(&mut t);
                libc::cfsetspeed(&mut t, libc::B115200);
                libc::tcsetattr(s, libc::TCSANOW, &t);
                libc::tcsetattr(m, libc::TCSANOW, &t);
            }
            // Spawned children (arduino-cli) must not inherit either end.
            libc::fcntl(m, libc::F_SETFD, libc::FD_CLOEXEC);
            libc::fcntl(s, libc::F_SETFD, libc::FD_CLOEXEC);
            let fl = libc::fcntl(m, libc::F_GETFL);
            libc::fcntl(m, libc::F_SETFL, fl | libc::O_NONBLOCK);
            Ok(Pty {
                master,
                _keeper: keeper,
                path,
            })
        }
    }

    /// Wait up to `ms` for data; then read what is there.
    pub fn read(fd: &OwnedFd, ms: i32) -> Vec<u8> {
        let mut p = libc::pollfd {
            fd: fd.as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        };
        // SAFETY: valid pollfd and buffer.
        unsafe {
            if libc::poll(&mut p, 1, ms) <= 0 {
                return Vec::new();
            }
            let mut buf = [0u8; 4096];
            let n = libc::read(fd.as_raw_fd(), buf.as_mut_ptr().cast(), buf.len());
            if n > 0 {
                buf[..n as usize].to_vec()
            } else {
                // Hangup or EOF: do not let the caller spin.
                std::thread::sleep(std::time::Duration::from_millis(5));
                Vec::new()
            }
        }
    }

    pub fn write(fd: &OwnedFd, mut data: &[u8]) {
        let mut spins = 0;
        while !data.is_empty() && spins < 200 {
            // SAFETY: valid buffer.
            let n = unsafe { libc::write(fd.as_raw_fd(), data.as_ptr().cast(), data.len()) };
            if n > 0 {
                data = &data[n as usize..];
            } else {
                spins += 1;
                std::thread::sleep(std::time::Duration::from_millis(2));
            }
        }
    }
}

/// Idle time after which a partially matched sync prefix is released to the sketch. Longer
/// than the gap between avrdude's drained sync probes (see docs/serial-ports.md).
#[cfg(unix)]
const SYNC_IDLE: std::time::Duration = std::time::Duration::from_millis(600);

/// Send to USART0 in chunks.
#[cfg(unix)]
fn to_usart(tx: &Sender<Command>, bytes: Vec<u8>) {
    for c in bytes.chunks(256) {
        let _ = tx.send(Command::SerialRx {
            index: 0,
            bytes: c.to_vec(),
        });
    }
}

/// Opens a pty, publishes the port file and starts the I/O thread.
#[cfg(unix)]
pub fn start_host(
    cfg: &SerialConfig,
    board: &str,
    board_toml: PathBuf,
    emu: Sender<Command>,
    from_sketch: Receiver<Vec<u8>>,
    is_running: Box<dyn Fn() -> bool + Send>,
) -> Result<PortHost, String> {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;
    use std::time::{Duration, Instant};
    let (proto, geo) =
        Protocol::for_board(board).ok_or_else(|| format!("unknown board {board}"))?;
    let dboard = DBoard::parse(board).ok_or_else(|| format!("unknown board {board}"))?;
    let pty = pty::open().map_err(|e| format!("open pty: {e}"))?;
    let id = format!("pinboard-{}", std::process::id());
    if let Some(d) = &cfg.ports_dir {
        pstate::write_port(
            d,
            &id,
            &pty.path,
            dboard,
            std::process::id(),
            cfg.identify_as_arduino,
        )
        .map_err(|e| format!("write port file: {e}"))?;
    }
    let stop = Arc::new(AtomicBool::new(false));
    let stop2 = stop.clone();
    let path = pty.path.clone();
    let thread = std::thread::Builder::new()
        .name("serial-port".into())
        .spawn(move || {
            // Move the whole struct in: closures capture disjoint fields, which would drop
            // the keeper fd (slave kept open) and lose raw mode / spin on hangup.
            let pty = pty;
            let trace = std::env::var_os("PINBOARD_SERIAL_TRACE").is_some();
            let t0 = Instant::now();
            let mut was_running = false;
            let mut router = Router::new(proto, geo);
            let mut last_boot = Instant::now();
            let mut last_rx = Instant::now();
            while !stop2.load(Ordering::SeqCst) {
                let data = pty::read(&pty.master, 20);
                if !data.is_empty() {
                    last_rx = Instant::now();
                    last_boot = last_rx;
                    if trace {
                        eprintln!("rx +{:?} {:02x?}", t0.elapsed(), data);
                    }
                    let in_bl = router.in_bootloader();
                    let o = router.feed(&data);
                    if o.entered {
                        if !in_bl {
                            was_running = is_running();
                        }
                        let _ = emu.send(Command::Stop);
                    }
                    if !o.to_usart.is_empty() {
                        to_usart(&emu, o.to_usart);
                    }
                    if !o.to_port.is_empty() {
                        pty::write(&pty.master, &o.to_port);
                    }
                    if let Some(fin) = o.finished {
                        match fin {
                            Some(image) => {
                                let _ = emu.send(Command::Program {
                                    board_toml: board_toml.clone(),
                                    image,
                                });
                            }
                            None => {
                                if was_running {
                                    let _ = emu.send(Command::Run);
                                }
                            }
                        }
                    }
                } else if last_rx.elapsed() > SYNC_IDLE {
                    let held = router.flush_held();
                    if !held.is_empty() {
                        to_usart(&emu, held);
                    }
                }
                if router.in_bootloader() && last_boot.elapsed() > Duration::from_secs(5) {
                    router.abort();
                    if was_running {
                        let _ = emu.send(Command::Run);
                    }
                }
                while let Ok(b) = from_sketch.try_recv() {
                    if !router.in_bootloader() {
                        pty::write(&pty.master, &b);
                    }
                }
            }
        })
        .map_err(|e| e.to_string())?;
    Ok(PortHost {
        path,
        id,
        board: dboard,
        ports_dir: cfg.ports_dir.clone(),
        stop,
        thread: Some(thread),
    })
}

#[cfg(not(unix))]
pub fn start_host(
    _cfg: &SerialConfig,
    _board: &str,
    _board_toml: PathBuf,
    _emu: Sender<Command>,
    _from_sketch: Receiver<Vec<u8>>,
    _is_running: Box<dyn Fn() -> bool + Send>,
) -> Result<PortHost, String> {
    Err("Windows needs a com0com virtual port pair (see docs/serial-ports.md)".into())
}

fn platform_dir(cfg: &SerialConfig) -> Option<PathBuf> {
    cfg.sketchbook
        .as_ref()
        .map(|s| s.join("hardware/pinboard/avr"))
}

impl Backend {
    /// Reconcile the port with the project state: exposed only with a project open and
    /// Program mode NOT owning the board. Call after open/create and mode changes.
    pub fn serial_sync(&self) {
        let (want, board, toml, emu, probe) = {
            let g = self.lock();
            let owns = g
                .folder
                .as_ref()
                .and_then(|f| f.meta.program_mode_enabled)
                .unwrap_or(false);
            // A saved project wins; otherwise the unsaved scratch project counts as open.
            let board = g
                .folder
                .as_ref()
                .map(|f| f.meta.controller.clone())
                .or_else(|| g.scratch_board.clone());
            let toml = board
                .as_ref()
                .map(|b| pinboard_engine::state::board_toml(&self.data_dir, b));
            (
                board.is_some() && !owns,
                board,
                toml,
                g.controller.emu.sender(),
                g.controller.emu.running_probe(),
            )
        };
        let blocked = self.lock().folder.is_some() && !want;
        let mut s = self.serial.lock().unwrap_or_else(|e| e.into_inner());
        s.blocked = blocked;
        // Drop the old host (and its feed) whenever the board or the allowance changes.
        let same = s.host.is_some() && want;
        if same
            && self
                .serial_board
                .lock()
                .map(|b| *b == board)
                .unwrap_or(false)
        {
            return;
        }
        s.host = None;
        self.lock().port_tx = None;
        if !want {
            return;
        }
        let (Some(board), Some(toml), Some(emu)) = (board.clone(), toml, emu) else {
            return;
        };
        let (tx, rx) = std::sync::mpsc::channel();
        match start_host(&s.cfg, &board, toml, emu, rx, Box::new(probe)) {
            Ok(h) => {
                s.host = Some(h);
                self.lock().port_tx = Some(tx);
                if let Ok(mut b) = self.serial_board.lock() {
                    *b = Some(board);
                }
            }
            Err(e) => eprintln!("serial port: {e}"),
        }
    }

    pub fn set_scratch_board(&self, board: Option<String>) {
        {
            let mut g = self.lock();
            g.folder = None;
            g.scratch_board = board;
        }
        self.serial_sync();
    }

    pub fn serial_port_status(&self) -> SerialStatus {
        let s = self.serial.lock().unwrap_or_else(|e| e.into_inner());
        let has_platform = platform_dir(&s.cfg)
            .map(|d| d.join("platform.txt").is_file() && d.join("bin/pinboard-discovery").is_file())
            .unwrap_or(false);
        // Installs made before the monitor existed have a platform but no monitor helper.
        let has_monitor = s
            .cfg
            .sketchbook
            .as_ref()
            .map(|sk| {
                sk.join(pinboard_discovery::install::MONITOR_DIR)
                    .join("pinboard-monitor")
                    .is_file()
            })
            .unwrap_or(false);
        let installed = has_platform && has_monitor;
        let project = {
            let g = self.lock();
            if g.folder.is_some() {
                "saved"
            } else if g.scratch_board.is_some() {
                "scratch"
            } else {
                "none"
            }
        };
        let mk = |state: &str, message: &str| SerialStatus {
            state: state.into(),
            installed,
            port: s.host.as_ref().map(|h| h.path.clone()),
            sketchbook: s
                .cfg
                .sketchbook
                .as_ref()
                .map(|p| p.to_string_lossy().into_owned()),
            board: self.serial_board.lock().ok().and_then(|b| b.clone()),
            project: project.into(),
            message: message.into(),
            identify_as_arduino: s.cfg.identify_as_arduino,
        };
        if cfg!(not(unix)) {
            return mk(
                "unsupported",
                "Windows needs a com0com virtual port pair; see docs/serial-ports.md.",
            );
        }
        if s.blocked {
            return mk("blocked", "Program mode is on for this project, so Pinboard keeps the board to itself and the port is hidden from the Arduino IDE. Turn Program mode off to expose it.");
        }
        if has_platform && !has_monitor {
            return mk(
                "needs_update",
                "Update the Arduino IDE connection: click Install again, then restart the Arduino IDE",
            );
        }
        if s.host.is_some() {
            return mk(
                "exposed",
                if installed {
                    "Restart the Arduino IDE once if it was already open, then pick Tools > Port > Pinboard virtual serial port"
                } else {
                    "The port is live, but the Arduino IDE cannot list it until you install the Arduino IDE connection."
                },
            );
        }
        if installed {
            mk(
                "installed",
                "The port appears as soon as a project is open: pick a board on the start screen (an unsaved project counts) or open a saved one.",
            )
        } else {
            mk(
                "not_installed",
                "The Arduino IDE connection is not installed yet.",
            )
        }
    }

    /// Writes the discovery platform into the sketchbook. Explicit user action only.
    pub fn serial_port_install(&self) -> Result<Vec<String>, String> {
        let s = self.serial.lock().unwrap_or_else(|e| e.into_inner());
        let sk = s
            .cfg
            .sketchbook
            .clone()
            .ok_or("no sketchbook folder known")?;
        let bin = s
            .cfg
            .discovery_bin
            .clone()
            .ok_or("pinboard-discovery executable not found next to the app")?;
        let mon = monitor_for(&bin);
        if !mon.is_file() {
            return Err(format!(
                "pinboard-monitor executable not found: {}",
                mon.display()
            ));
        }
        let dir =
            pinboard_discovery::install::install(&sk, &bin, &mon).map_err(|e| e.to_string())?;
        let mut out: Vec<String> = ["platform.txt", "boards.txt", "bin/pinboard-discovery"]
            .iter()
            .map(|f| dir.join(f).to_string_lossy().into_owned())
            .collect();
        out.push(
            sk.join(pinboard_discovery::install::MONITOR_DIR)
                .join("pinboard-monitor")
                .to_string_lossy()
                .into_owned(),
        );
        Ok(out)
    }

    /// Turns "identify as an Arduino" on or off: persists it, and rewrites the live port file
    /// so the discovery tool re-adds the port. The platform files do not change (they carry
    /// no vid/pid either way); the IDE must be restarted to pick the change up.
    pub fn serial_set_identify(&self, on: bool) -> Result<(), String> {
        let mut s = self.serial.lock().unwrap_or_else(|e| e.into_inner());
        s.cfg.identify_as_arduino = on;
        save_identify(s.cfg.ports_dir.as_deref(), on).map_err(|e| format!("save setting: {e}"))?;
        if let Some(h) = &s.host {
            h.set_identify(on)
                .map_err(|e| format!("write port file: {e}"))?;
        }
        Ok(())
    }

    pub fn serial_port_uninstall(&self) -> Result<(), String> {
        let s = self.serial.lock().unwrap_or_else(|e| e.into_inner());
        let sk = s
            .cfg
            .sketchbook
            .clone()
            .ok_or("no sketchbook folder known")?;
        pinboard_discovery::install::uninstall(&sk).map_err(|e| e.to_string())
    }

    #[cfg(all(test, unix))]
    pub(crate) fn set_serial_config(&self, cfg: SerialConfig) {
        self.serial.lock().unwrap().cfg = cfg;
    }
}

/// The start-screen board card opened an unsaved project (`Some(board)`), or the user went
/// back to the start screen (`None`). Either way no saved project is current any more
/// (the UI's `info` is null), so the backend folder is dropped; `adopt` re-sets it on open.
#[tauri::command]
pub fn serial_scratch_board(b: State<Backend>, board: Option<String>) {
    b.set_scratch_board(board);
}

#[tauri::command]
pub fn serial_port_status(b: State<Backend>) -> SerialStatus {
    b.serial_port_status()
}
#[tauri::command]
pub fn serial_port_install(b: State<Backend>) -> Result<Vec<String>, String> {
    let r = b.serial_port_install();
    b.serial_sync();
    r
}
#[tauri::command]
pub fn serial_set_identify(b: State<Backend>, enabled: bool) -> Result<(), String> {
    b.serial_set_identify(enabled)
}
#[tauri::command]
pub fn serial_port_uninstall(b: State<Backend>) -> Result<(), String> {
    b.serial_port_uninstall()
}

/// Shared with `Backend` construction.
pub(crate) type BoardSlot = Mutex<Option<String>>;

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    fn cfg(d: &std::path::Path) -> SerialConfig {
        SerialConfig {
            sketchbook: Some(d.join("sketchbook")),
            ports_dir: Some(d.join("ports")),
            discovery_bin: None,
            identify_as_arduino: false,
        }
    }

    /// The staged sidecar (build.rs) must be executable: the app bundle copies it as-is and
    /// Tauri copies it over target/<profile>/pinboard-discovery.
    #[test]
    fn bundled_discovery_is_executable() {
        let p = find_bundled_discovery().expect("bundled discovery binary staged by build.rs");
        assert!(p.is_file());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&p).unwrap().permissions().mode();
            assert!(
                mode & 0o111 != 0,
                "not executable: {} ({mode:o})",
                p.display()
            );
        }
    }

    #[test]
    fn program_mode_blocks_and_unblocks_port_and_install_is_sandboxed() {
        let d = tempfile::tempdir().unwrap();
        let root = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."));
        let b = Backend::new(root, d.path().join("recent.json")).unwrap();
        let fake_bin = d.path().join("fake-discovery");
        std::fs::write(&fake_bin, "bin").unwrap();
        std::fs::write(d.path().join("fake-monitor"), "bin").unwrap();
        let mut c = cfg(d.path());
        c.discovery_bin = Some(fake_bin);
        b.set_serial_config(c.clone());
        assert_eq!(b.serial_port_status().state, "not_installed");
        let files = b.serial_port_install().unwrap();
        assert_eq!(files.len(), 4);
        assert!(files
            .iter()
            .all(|f| f.starts_with(d.path().to_str().unwrap())));
        assert_eq!(b.serial_port_install().unwrap(), files); // idempotent
        assert_eq!(b.serial_port_status().state, "installed");
        b.project_create(d.path().to_str().unwrap(), "P", "", "uno")
            .unwrap();
        let s = b.serial_port_status();
        assert_eq!(s.state, "exposed");
        assert!(s.port.is_some());
        b.set_program_mode_enabled(Some(true)).unwrap();
        let s = b.serial_port_status();
        assert_eq!((s.state.as_str(), s.port), ("blocked", None));
        assert!(pstate::read_ports(c.ports_dir.as_ref().unwrap(), &|_| true).is_empty());
        b.set_program_mode_enabled(Some(false)).unwrap();
        assert_eq!(b.serial_port_status().state, "exposed");
        b.serial_port_uninstall().unwrap();
        assert!(!c.sketchbook.unwrap().join("hardware").exists());
    }

    /// An install from before the monitor helper existed has a platform but no monitor:
    /// it must say so, and the same Install command must repair it.
    #[test]
    fn install_without_monitor_needs_update() {
        let d = tempfile::tempdir().unwrap();
        let root = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."));
        let b = Backend::new(root, d.path().join("recent.json")).unwrap();
        let fake_bin = d.path().join("fake-discovery");
        std::fs::write(&fake_bin, "bin").unwrap();
        std::fs::write(d.path().join("fake-monitor"), "bin").unwrap();
        let mut c = cfg(d.path());
        c.discovery_bin = Some(fake_bin);
        b.set_serial_config(c.clone());
        b.serial_port_install().unwrap();
        assert_eq!(b.serial_port_status().state, "installed");
        let sk = c.sketchbook.clone().unwrap();
        std::fs::remove_file(
            sk.join(pinboard_discovery::install::MONITOR_DIR)
                .join("pinboard-monitor"),
        )
        .unwrap();
        let s = b.serial_port_status();
        assert_eq!(s.state, "needs_update");
        assert!(!s.installed);
        assert_eq!(
            s.message,
            "Update the Arduino IDE connection: click Install again, then restart the Arduino IDE"
        );
        b.serial_port_install().unwrap();
        assert_eq!(b.serial_port_status().state, "installed");
        b.serial_port_uninstall().unwrap();
    }

    #[test]
    fn pty_client_gets_serial_and_uploads() {
        let d = tempfile::tempdir().unwrap();
        let c = cfg(d.path());
        let (etx, erx) = std::sync::mpsc::channel();
        let (stx, srx) = std::sync::mpsc::channel();
        let host = start_host(
            &c,
            "uno",
            PathBuf::from("/x/board.toml"),
            etx,
            srx,
            Box::new(|| true),
        )
        .unwrap();
        // port file published and valid
        let ports = pstate::read_ports(c.ports_dir.as_ref().unwrap(), &|_| true);
        assert_eq!(ports.len(), 1);
        assert_eq!(ports[0].address, host.path);
        // client side: open slave like a terminal program
        let mut f = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(&host.path)
            .unwrap();
        use std::io::{Read, Write};
        // Serial tools (avrdude, the IDE monitor) put the port in raw mode themselves.
        {
            use std::os::fd::AsRawFd;
            let fd = f.as_raw_fd();
            // SAFETY: valid fd and termios struct.
            unsafe {
                let mut t: libc::termios = std::mem::zeroed();
                assert_eq!(libc::tcgetattr(fd, &mut t), 0);
                libc::cfmakeraw(&mut t);
                assert_eq!(libc::tcsetattr(fd, libc::TCSANOW, &t), 0);
            }
        }
        stx.send(b"hi\n".to_vec()).unwrap();
        let mut buf = [0u8; 3];
        f.read_exact(&mut buf).unwrap();
        assert_eq!(&buf, b"hi\n");
        f.write_all(b"abc").unwrap();
        let end = Instant::now() + Duration::from_secs(3);
        let mut got = Vec::new();
        while got.len() < 3 && Instant::now() < end {
            if let Ok(Command::SerialRx { bytes, .. }) = erx.recv_timeout(Duration::from_millis(50))
            {
                got.extend(bytes);
            }
        }
        assert_eq!(got, b"abc");
        // STK500 sync: answered on the port, sketch stopped
        f.write_all(&[0x30, 0x20, 0x30, 0x20, 0x30, 0x20]).unwrap();
        let mut r = [0u8; 2];
        f.read_exact(&mut r).unwrap();
        assert_eq!(r, [0x14, 0x10]);
        let cmd = erx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert!(matches!(cmd, Command::Stop));
        drop(host);
        assert!(pstate::read_ports(c.ports_dir.as_ref().unwrap(), &|_| true).is_empty());
    }

    fn raw_echo(path: &str) -> bool {
        use std::os::fd::AsRawFd;
        let f = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(path)
            .unwrap();
        // SAFETY: valid fd and termios struct.
        unsafe {
            let mut t: libc::termios = std::mem::zeroed();
            assert_eq!(libc::tcgetattr(f.as_raw_fd(), &mut t), 0);
            t.c_lflag & libc::ECHO != 0
        }
    }

    #[test]
    fn keeper_fd_stays_open_so_port_stays_raw_and_idle_does_not_spin() {
        let d = tempfile::tempdir().unwrap();
        let c = cfg(d.path());
        let (etx, _erx) = std::sync::mpsc::channel();
        let (_stx, srx) = std::sync::mpsc::channel();
        let host =
            start_host(&c, "uno", PathBuf::from("/x"), etx, srx, Box::new(|| false)).unwrap();
        assert!(!raw_echo(&host.path), "echo on at first open");
        // client opened and closed: with the keeper gone the settings would reset
        std::thread::sleep(Duration::from_millis(100));
        assert!(!raw_echo(&host.path), "raw mode lost after a client cycle");
        // no client: the master must neither see EOF nor spin
        let p = pty::open().unwrap();
        let t = Instant::now();
        let mut loops = 0;
        while t.elapsed() < Duration::from_millis(200) {
            assert!(pty::read(&p.master, 20).is_empty());
            loops += 1;
        }
        assert!(loops <= 12, "read loop spins: {loops} iterations in 200 ms");
        // FD_CLOEXEC on both ends
        use std::os::fd::AsRawFd;
        for fd in [p.master.as_raw_fd(), p._keeper.as_raw_fd()] {
            // SAFETY: valid fd.
            assert!(unsafe { libc::fcntl(fd, libc::F_GETFD) } & libc::FD_CLOEXEC != 0);
        }
    }

    #[test]
    fn running_sketch_text_with_zero_space_is_not_a_reset() {
        let d = tempfile::tempdir().unwrap();
        let c = cfg(d.path());
        let (etx, erx) = std::sync::mpsc::channel();
        let (_stx, srx) = std::sync::mpsc::channel();
        let host = start_host(&c, "uno", PathBuf::from("/x"), etx, srx, Box::new(|| true)).unwrap();
        use std::io::Write;
        let mut f = std::fs::OpenOptions::new()
            .write(true)
            .open(&host.path)
            .unwrap();
        f.write_all(b"value 0 \n0 ").unwrap();
        let end = Instant::now() + Duration::from_secs(3);
        let mut got = Vec::new();
        while got.len() < 11 && Instant::now() < end {
            match erx.recv_timeout(Duration::from_millis(50)) {
                Ok(Command::SerialRx { bytes, .. }) => got.extend(bytes),
                Ok(other) => panic!("unexpected command {other:?}"),
                Err(_) => {}
            }
        }
        assert_eq!(got, b"value 0 \n0 ");
    }

    /// Reproducible evidence run against the real avrdude of the Arduino IDE.
    /// `PINBOARD_REAL_AVRDUDE=<avrdude> [PINBOARD_AVRDUDE_CONF=<avrdude.conf>]
    ///  cargo test -p pinboard-desktop real_avrdude -- --ignored --nocapture`
    /// Set `PINBOARD_SERIAL_TRACE=1` to log the exact bytes avrdude sends.
    #[test]
    #[ignore]
    fn real_avrdude_uploads_uno_and_mega() {
        use pinboard_engine::emulator::EmulatorHandle;
        let Some(exe) = std::env::var_os("PINBOARD_REAL_AVRDUDE") else {
            eprintln!("PINBOARD_REAL_AVRDUDE not set; skipped");
            return;
        };
        let root = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."));
        for (board, part, prog, hex, verify) in [
            (
                "uno",
                "atmega328p",
                "arduino",
                "blink_classic_uno.hex",
                true,
            ),
            (
                "uno",
                "atmega328p",
                "arduino",
                "blink_classic_uno.hex",
                false,
            ),
            (
                "mega2560",
                "atmega2560",
                "wiring",
                "blink_classic_mega2560.hex",
                true,
            ),
            (
                "mega2560",
                "atmega2560",
                "wiring",
                "blink_classic_mega2560.hex",
                false,
            ),
            ("mega2560", "atmega2560", "wiring", "@big", true),
            ("mega2560", "atmega2560", "wiring", "@big", false),
        ] {
            let d = tempfile::tempdir().unwrap();
            let c = cfg(d.path());
            let emu = EmulatorHandle::spawn();
            emu.send(Command::SetSpeed(100.0));
            let (_stx, srx) = std::sync::mpsc::channel();
            let toml = pinboard_engine::state::board_toml(&root, board);
            let host = start_host(
                &c,
                board,
                toml,
                emu.sender().unwrap(),
                srx,
                Box::new(emu.running_probe()),
            )
            .unwrap();
            let mut cmd = std::process::Command::new(&exe);
            if let Some(conf) = std::env::var_os("PINBOARD_AVRDUDE_CONF") {
                cmd.arg("-C").arg(conf);
            }
            cmd.args(["-v", "-p", part, "-c", prog, "-b", "115200", "-D"])
                .arg("-P")
                .arg(&host.path);
            if !verify {
                cmd.arg("-V");
            }
            let hex_path = if hex == "@big" {
                // synthetic image above 128 KB, uploaded through extended addressing
                let img: Vec<u8> = (0..0x3F000u32)
                    .map(|i| (i.wrapping_mul(31) >> 3) as u8)
                    .collect();
                let p = d.path().join("big.hex");
                std::fs::write(&p, pinboard_engine::bootloader::image_to_hex(&img)).unwrap();
                p
            } else {
                root.join("firmware/out").join(hex)
            };
            cmd.arg(format!("-Uflash:w:{}:i", hex_path.display()));
            let out = cmd.output().unwrap();
            let text = String::from_utf8_lossy(&out.stderr).into_owned();
            eprintln!("== {board} verify={verify} status={:?}\n{text}", out.status);
            assert!(out.status.success(), "avrdude failed for {board}");
            if hex == "@big" {
                continue;
            }
            let end = Instant::now() + Duration::from_secs(20);
            while emu.snapshot().toggles.get(13).copied().unwrap_or(0) < 2 {
                assert!(Instant::now() < end, "D13 did not toggle after upload");
                std::thread::sleep(Duration::from_millis(10));
            }
        }
    }

    /// Scratch projects (start-screen card, never saved) expose the port too.
    #[test]
    fn scratch_project_exposes_port_and_home_removes_it() {
        let d = tempfile::tempdir().unwrap();
        let root = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."));
        let b = Backend::new(root, d.path().join("recent.json")).unwrap();
        let c = cfg(d.path());
        b.set_serial_config(c.clone());
        assert_eq!(b.serial_port_status().project, "none");
        b.set_scratch_board(Some("uno".into()));
        let s = b.serial_port_status();
        assert_eq!(
            (s.state.as_str(), s.project.as_str()),
            ("exposed", "scratch")
        );
        assert!(s.port.is_some());
        assert_eq!(
            pstate::read_ports(c.ports_dir.as_ref().unwrap(), &|_| true).len(),
            1
        );
        b.set_scratch_board(None);
        assert_eq!(b.serial_port_status().state, "not_installed");
        assert!(pstate::read_ports(c.ports_dir.as_ref().unwrap(), &|_| true).is_empty());
    }

    fn port_file(c: &SerialConfig) -> serde_json::Value {
        let dir = c.ports_dir.as_ref().unwrap();
        let f = std::fs::read_dir(dir)
            .unwrap()
            .flatten()
            .find(|e| e.path().extension().is_some_and(|x| x == "json"))
            .expect("a port file");
        serde_json::from_str(&std::fs::read_to_string(f.path()).unwrap()).unwrap()
    }

    /// Default off: the port file and status carry no opt-in. Toggling rewrites the live port
    /// file, is persisted next to the ports and is read back on the next start.
    #[test]
    fn identify_as_arduino_defaults_off_and_is_plumbed_and_persisted() {
        let d = tempfile::tempdir().unwrap();
        let root = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."));
        let b = Backend::new(root, d.path().join("recent.json")).unwrap();
        let c = cfg(d.path());
        assert!(!load_identify(c.ports_dir.as_deref()), "default off");
        b.set_serial_config(c.clone());
        assert!(!b.serial_port_status().identify_as_arduino);
        b.set_scratch_board(Some("uno".into()));
        let f = port_file(&c);
        assert!(f.get("identify_as_arduino").is_none(), "{f}");
        // The status listing lists nothing with Arduino IDs while off.
        let ports = pstate::read_ports(c.ports_dir.as_ref().unwrap(), &|_| true);
        assert!(!ports[0].identify_as_arduino);

        b.serial_set_identify(true).unwrap();
        assert!(b.serial_port_status().identify_as_arduino);
        assert_eq!(port_file(&c)["identify_as_arduino"], true);
        assert!(
            pstate::read_ports(c.ports_dir.as_ref().unwrap(), &|_| true)[0].identify_as_arduino
        );
        assert!(load_identify(c.ports_dir.as_deref()), "persisted");
        // A fresh start (new host) honours the persisted value.
        b.set_scratch_board(None);
        b.set_scratch_board(Some("mega2560".into()));
        assert_eq!(port_file(&c)["identify_as_arduino"], true);
        assert_eq!(port_file(&c)["board"], "mega2560");

        b.serial_set_identify(false).unwrap();
        assert!(port_file(&c).get("identify_as_arduino").is_none());
        assert!(!load_identify(c.ports_dir.as_deref()));
        // The settings file is not a port.
        assert_eq!(
            pstate::read_ports(c.ports_dir.as_ref().unwrap(), &|_| true).len(),
            1
        );
    }

    #[test]
    fn identify_setting_garbage_means_off() {
        let d = tempfile::tempdir().unwrap();
        for bad in [
            "",
            "{",
            "true",
            r#"{"identify_as_arduino":"true"}"#,
            r#"{"identify_as_arduino":1}"#,
        ] {
            std::fs::write(d.path().join(SETTINGS_FILE), bad).unwrap();
            assert!(!load_identify(Some(d.path())), "{bad}");
        }
        std::fs::write(
            d.path().join(SETTINGS_FILE),
            r#"{"identify_as_arduino":true}"#,
        )
        .unwrap();
        assert!(load_identify(Some(d.path())));
    }

    /// Real chain with the Arduino IDE's own arduino-cli, all in scratch dirs. Run with
    /// `scripts/ide-visibility-check.sh`; needs PINBOARD_ARDUINO_CLI.
    #[test]
    #[ignore]
    fn arduino_cli_lists_the_virtual_port_after_install() {
        for (board, pid, fqbn) in [
            ("uno", "0x0043", "arduino:avr:uno"),
            ("mega2560", "0x0042", "arduino:avr:mega"),
        ] {
            // Default (off): no USB IDs, no matched board. Opt-in: matched as before.
            check_arduino_cli_lists_port(board, pid, fqbn, false);
            check_arduino_cli_lists_port(board, pid, fqbn, true);
        }
    }

    fn check_arduino_cli_lists_port(board: &str, pid: &str, fqbn: &str, identify: bool) {
        use std::process::Command as P;
        let cli = std::env::var("PINBOARD_ARDUINO_CLI").expect("PINBOARD_ARDUINO_CLI");
        let d = tempfile::tempdir().unwrap();
        let root = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."));
        let b = Backend::new(root, d.path().join("recent.json")).unwrap();
        let mut c = cfg(d.path());
        c.discovery_bin = find_bundled_discovery();
        c.identify_as_arduino = identify;
        assert!(
            c.discovery_bin.is_some(),
            "bundled discovery binary not found"
        );
        b.set_serial_config(c.clone());
        let yaml = d.path().join("arduino-cli.yaml");
        let (sk, data) = (c.sketchbook.clone().unwrap(), d.path().join("data"));
        std::fs::write(
            &yaml,
            format!(
                "directories:\n  user: {}\n  data: {}\n  downloads: {}\n",
                sk.display(),
                data.display(),
                d.path().join("dl").display()
            ),
        )
        .unwrap();
        let list = || -> String {
            let mut p = P::new(&cli);
            p.args([
                "--config-file",
                yaml.to_str().unwrap(),
                "board",
                "list",
                "--format",
                "json",
            ]);
            p.env("PINBOARD_PORTS_DIR", c.ports_dir.as_ref().unwrap());
            String::from_utf8_lossy(&p.output().unwrap().stdout).into_owned()
        };
        b.set_scratch_board(Some(board.into()));
        let port = b
            .serial_port_status()
            .port
            .expect("port exposed for scratch project");
        assert!(!list().contains(&port), "listed before install");
        b.serial_port_install().unwrap();
        // `board list` matching is occasionally empty on the first call: retry a few times.
        // VID/PID/protocol are hard assertions; the matched FQBN is soft (needs the board core).
        let mut ours = serde_json::Value::Null;
        let mut out = serde_json::Value::Null;
        for attempt in 0..5 {
            out = serde_json::from_str(&list()).unwrap();
            let found = out["detected_ports"]
                .as_array()
                .unwrap()
                .iter()
                .find(|p| p["port"]["address"] == port.as_str())
                .cloned();
            if let Some(f) = found {
                let matched = f["matching_boards"][0]["fqbn"] == fqbn;
                ours = f;
                if matched || !identify {
                    break;
                }
            }
            if attempt < 4 {
                std::thread::sleep(Duration::from_millis(500));
            }
        }
        assert!(ours.is_object(), "port {port} not listed: {out}");
        assert_eq!(ours["port"]["protocol"], "pinboard");
        if identify {
            assert_eq!(ours["port"]["properties"]["vid"], "0x2341");
            assert_eq!(ours["port"]["properties"]["pid"], pid);
            if ours["matching_boards"][0]["fqbn"] != fqbn {
                eprintln!("WARN: {port} matched no {fqbn} after retries: {ours}");
            }
        } else {
            let t = ours.to_string();
            assert!(
                ours["port"]["properties"].get("vid").is_none()
                    && ours["port"]["properties"].get("pid").is_none()
                    && !t.contains("2341"),
                "USB IDs advertised while off: {t}"
            );
            assert!(
                ours.get("matching_boards")
                    .is_none_or(|m| m.as_array().is_none_or(|a| a.is_empty())),
                "board matched without USB IDs: {t}"
            );
        }
        // Program mode on (saved project): hidden again.
        b.project_create(d.path().to_str().unwrap(), "P", "", board)
            .unwrap();
        b.set_program_mode_enabled(Some(true)).unwrap();
        assert!(!list().contains("pinboard-"), "listed in Program mode");
        eprintln!(
            "OK: arduino-cli lists {port} (identify_as_arduino={identify}) for {board}: {}",
            if identify {
                format!("2341:{pid}, fqbn {fqbn}")
            } else {
                "no vid/pid, no matched board".to_string()
            }
        );
    }

    /// Real chain, all in scratch dirs: install, `arduino-cli upload` (protocol pinboard, the
    /// serial_echo sketch) and `arduino-cli monitor` echo round trip, per board and monitor baud.
    /// Run with `scripts/ide-visibility-check.sh`. Needs PINBOARD_ARDUINO_CLI and a read-only
    /// Arduino data dir with the arduino:avr core (PINBOARD_ARDUINO_PACKAGES, default
    /// ~/Library/Arduino15/packages/arduino); it is copied into the scratch data dir.
    #[test]
    #[ignore]
    fn arduino_cli_uploads_and_monitor_echoes() {
        use std::io::{Read, Write};
        use std::process::{Command as P, Stdio};
        let cli = std::env::var("PINBOARD_ARDUINO_CLI").expect("PINBOARD_ARDUINO_CLI");
        let src = std::env::var("PINBOARD_ARDUINO_PACKAGES").unwrap_or_else(|_| {
            format!(
                "{}/Library/Arduino15/packages/arduino",
                std::env::var("HOME").unwrap()
            )
        });
        let root = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."));
        for (board, fqbn, baud) in [
            ("mega2560", "arduino:avr:mega", "9600"),
            ("uno", "arduino:avr:uno", "115200"),
        ] {
            let d = tempfile::tempdir().unwrap();
            let b = Backend::new(root.clone(), d.path().join("recent.json")).unwrap();
            let mut c = cfg(d.path());
            c.discovery_bin = find_bundled_discovery();
            // Upload uses an explicit FQBN, so it must work with the opt-in off (default) and on.
            c.identify_as_arduino = std::env::var_os("PINBOARD_IDENTIFY").is_some_and(|v| v == "1");
            b.set_serial_config(c.clone());
            let data = d.path().join("data");
            std::fs::create_dir_all(data.join("packages")).unwrap();
            let st = P::new("cp")
                .args(["-R", &src, data.join("packages").to_str().unwrap()])
                .status()
                .unwrap();
            assert!(st.success());
            let yaml = d.path().join("arduino-cli.yaml");
            std::fs::write(
                &yaml,
                format!(
                    "directories:\n  user: {}\n  data: {}\n  downloads: {}\n",
                    c.sketchbook.as_ref().unwrap().display(),
                    data.display(),
                    d.path().join("dl").display()
                ),
            )
            .unwrap();
            b.set_scratch_board(Some(board.into()));
            b.serial_port_install().unwrap();
            let port = b.serial_port_status().port.expect("port exposed");
            let hex = root.join(format!("firmware/out/serial_echo_{board}.hex"));
            let cli_cmd = |args: &[&str]| {
                let mut p = P::new(&cli);
                p.args(["--config-file", yaml.to_str().unwrap()]).args(args);
                p.env("PINBOARD_PORTS_DIR", c.ports_dir.as_ref().unwrap());
                p
            };
            let stop = std::sync::atomic::AtomicBool::new(false);
            // Sets `stop` on drop, so a panic anywhere below still ends the poll thread and the
            // scope can join it (otherwise a failing assert would hang the test forever).
            struct StopOnDrop<'a>(&'a std::sync::atomic::AtomicBool);
            impl Drop for StopOnDrop<'_> {
                fn drop(&mut self) {
                    self.0.store(true, std::sync::atomic::Ordering::SeqCst);
                }
            }
            std::thread::scope(|sc| {
                sc.spawn(|| {
                    while !stop.load(std::sync::atomic::Ordering::SeqCst) {
                        b.poll_snapshot(Instant::now());
                        std::thread::sleep(Duration::from_millis(5));
                    }
                });
                let _stop_guard = StopOnDrop(&stop);
                let upload = || {
                    cli_cmd(&[
                        "upload",
                        "-p",
                        &port,
                        "--protocol",
                        "pinboard",
                        "-b",
                        fqbn,
                        "--input-file",
                        hex.to_str().unwrap(),
                        "-v",
                    ])
                    .output()
                    .unwrap()
                };
                let mut up = upload();
                // Known arduino-cli race (~2.5-5%): upload can report "port not found" even though
                // discovery already sent `add`. Retry once, and only for that error.
                if !up.status.success()
                    && String::from_utf8_lossy(&up.stderr).contains("port not found")
                {
                    eprintln!("== note: {board}: upload hit 'port not found' race, retrying once");
                    up = upload();
                }
                eprintln!(
                    "== upload {board}: {:?}\n{}{}",
                    up.status,
                    String::from_utf8_lossy(&up.stdout),
                    String::from_utf8_lossy(&up.stderr)
                );
                assert!(up.status.success(), "upload failed for {board}");
                let cfgarg = format!("baudrate={baud}");
                let mut mon = cli_cmd(&[
                    "monitor",
                    "-p",
                    &port,
                    "--protocol",
                    "pinboard",
                    "-b",
                    fqbn,
                    "--config",
                    &cfgarg,
                ])
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .unwrap();
                let mut out = mon.stdout.take().unwrap();
                let rd = std::thread::spawn(move || {
                    let mut v = Vec::new();
                    let mut buf = [0u8; 256];
                    while let Ok(n) = out.read(&mut buf) {
                        if n == 0 {
                            break;
                        }
                        v.extend_from_slice(&buf[..n]);
                    }
                    v
                });
                std::thread::sleep(Duration::from_millis(1500));
                let mut sin = mon.stdin.take().unwrap();
                sin.write_all(b"pinboard-echo-42\n").unwrap();
                sin.flush().unwrap();
                std::thread::sleep(Duration::from_secs(3));
                let _ = mon.kill();
                let _ = mon.wait();
                let got = String::from_utf8_lossy(&rd.join().unwrap()).into_owned();
                eprintln!("== monitor {board} @{baud} received: {got:?}");
                assert!(
                    got.contains("pinboard-echo-42"),
                    "no echo for {board}: {got:?}"
                );
            });
        }
        eprintln!("OK: arduino-cli upload + monitor echo, uno and mega");
    }
}

#[cfg(test)]
mod sketchbook_tests {
    use super::*;

    fn home_with_yaml(yaml: Option<&str>) -> tempfile::TempDir {
        let d = tempfile::tempdir().unwrap();
        if let Some(y) = yaml {
            std::fs::create_dir(d.path().join(".arduinoIDE")).unwrap();
            std::fs::write(d.path().join(".arduinoIDE/arduino-cli.yaml"), y).unwrap();
        }
        d
    }
    fn sb(h: &tempfile::TempDir, ov: Option<&str>, linux: bool) -> PathBuf {
        resolve_sketchbook(ov, h.path().to_str(), linux).unwrap()
    }

    #[test]
    fn os_defaults() {
        let h = home_with_yaml(None);
        assert_eq!(sb(&h, None, true), h.path().join("Arduino"));
        // macOS and Windows: unchanged from the verified behaviour.
        assert_eq!(sb(&h, None, false), h.path().join("Documents/Arduino"));
        assert_eq!(resolve_sketchbook(None, None, true), None);
    }

    #[test]
    fn ide_config_beats_default_and_env_beats_ide() {
        let h = home_with_yaml(Some(
            "board_manager:\n  additional_urls: []\ndirectories:\n  data: /x/data\n  user: \"/x/My Sketches\"\n",
        ));
        assert_eq!(sb(&h, None, true), PathBuf::from("/x/My Sketches"));
        assert_eq!(sb(&h, None, false), PathBuf::from("/x/My Sketches"));
        assert_eq!(sb(&h, Some("/env/sb"), true), PathBuf::from("/env/sb"));
    }

    #[test]
    fn ide_yaml_edge_cases() {
        // `user:` outside `directories:` is ignored; missing key falls back.
        let h = home_with_yaml(Some("logging:\n  user: nope\ndirectories:\n  data: /d\n"));
        assert_eq!(sb(&h, None, true), h.path().join("Arduino"));
        let h = home_with_yaml(Some("directories:\n    user: '/single'\nother:\n  x: 1\n"));
        assert_eq!(sb(&h, None, false), PathBuf::from("/single"));
        let h = home_with_yaml(Some("directories:\n  user:\n"));
        assert_eq!(sb(&h, None, false), h.path().join("Documents/Arduino"));
    }

    #[test]
    fn ide_yaml_comments_quotes_and_tilde() {
        let cases: &[(&str, &str)] = &[
            // Trailing comments after unquoted and quoted values.
            ("directories:\n  user: /x/Sk # mine\n", "/x/Sk"),
            ("directories:\n  user: \"/x/Sk\" # mine\n", "/x/Sk"),
            ("directories:\n  user: '/x/Sk' # mine\n", "/x/Sk"),
            // A `#` inside quotes is part of the path; without whitespace it is too.
            ("directories:\n  user: \"/x/Sk#1\"\n", "/x/Sk#1"),
            ("directories:\n  user: \"/x/Sk #1\" # c\n", "/x/Sk #1"),
            ("directories:\n  user: /x/Sk#1\n", "/x/Sk#1"),
            // A `#` that starts the value is a comment, so the value is empty (default).
            ("directories:\n  user: # c\n", ""),
            // Comment on the `directories:` line itself, and CRLF line endings.
            ("directories: # c\r\n  user: /x/Sk\r\n", "/x/Sk"),
            ("directories:\r\n  user: \"/x/Sk\" # c\r\n", "/x/Sk"),
            // Unterminated quote is treated as empty (default).
            ("directories:\n  user: \"/x/Sk\n", ""),
        ];
        for (yaml, want) in cases {
            let h = home_with_yaml(Some(yaml));
            let got = sb(&h, None, true);
            if want.is_empty() {
                assert_eq!(got, h.path().join("Arduino"), "yaml: {yaml:?}");
            } else {
                assert_eq!(got, PathBuf::from(want), "yaml: {yaml:?}");
            }
        }
    }

    #[test]
    fn ide_yaml_tilde_expansion() {
        let h = home_with_yaml(Some("directories:\n  user: ~/Sketches\n"));
        assert_eq!(sb(&h, None, true), h.path().join("Sketches"));
        let h = home_with_yaml(Some("directories:\n  user: \"~/My Sketches\" # c\n"));
        assert_eq!(sb(&h, None, false), h.path().join("My Sketches"));
        let h = home_with_yaml(Some("directories:\n  user: ~\n"));
        assert_eq!(sb(&h, None, true), h.path().to_path_buf());
        // `~user/...` is not expanded: falls back to the OS default.
        let h = home_with_yaml(Some("directories:\n  user: ~bob/Sketches\n"));
        assert_eq!(sb(&h, None, true), h.path().join("Arduino"));
        assert_eq!(sb(&h, None, false), h.path().join("Documents/Arduino"));
        // The env override is never tilde-expanded or changed.
        let h = home_with_yaml(Some("directories:\n  user: ~/Sketches\n"));
        assert_eq!(sb(&h, Some("~/env"), true), PathBuf::from("~/env"));
    }
}
