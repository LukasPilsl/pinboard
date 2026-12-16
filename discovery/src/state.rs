//! Port state files: one JSON file per live virtual port, written by the app.
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PortEntry {
    pub id: String,
    pub address: String,
    pub board: Board,
    pub pid: u32,
    /// Advertise Arduino's USB vendor/product IDs so the IDE auto-selects the board.
    /// Opt-in, default off: without it the port carries no vid/pid.
    pub identify_as_arduino: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Board {
    Uno,
    Mega2560,
}

impl Board {
    pub fn parse(s: &str) -> Option<Board> {
        match s {
            "uno" => Some(Board::Uno),
            "mega2560" => Some(Board::Mega2560),
            _ => None,
        }
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Board::Uno => "uno",
            Board::Mega2560 => "mega2560",
        }
    }
    pub fn vid(self) -> &'static str {
        "0x2341"
    }
    pub fn pid(self) -> &'static str {
        match self {
            Board::Uno => "0x0043",
            Board::Mega2560 => "0x0042",
        }
    }
}

/// Default state dir: `PINBOARD_PORTS_DIR`, else the per-OS config location
/// (`XDG_CONFIG_HOME` if absolute, `%APPDATA%` on Windows).
pub fn default_dir(
    env_override: Option<&str>,
    xdg: Option<&str>,
    appdata: Option<&str>,
    home: Option<&str>,
) -> Option<PathBuf> {
    if let Some(d) = env_override.filter(|d| !d.is_empty()) {
        return Some(PathBuf::from(d));
    }
    if cfg!(windows) {
        if let Some(a) = appdata.filter(|a| !a.is_empty()) {
            return Some(Path::new(a).join("pinboard/ports"));
        }
    }
    if !cfg!(target_os = "macos") {
        if let Some(x) = xdg.filter(|x| Path::new(x).is_absolute()) {
            return Some(Path::new(x).join("pinboard/ports"));
        }
    }
    let home = Path::new(home.filter(|h| !h.is_empty())?);
    if cfg!(target_os = "macos") {
        Some(home.join("Library/Application Support/pinboard/ports"))
    } else {
        Some(home.join(".config/pinboard/ports"))
    }
}

/// Is `address` a serial device we are willing to hand to other tools?
#[cfg(unix)]
pub fn valid_address(address: &str) -> bool {
    use std::os::unix::fs::FileTypeExt;
    Path::new(address).is_absolute()
        && std::fs::metadata(address)
            .map(|m| m.file_type().is_char_device())
            .unwrap_or(false)
}

#[cfg(not(unix))]
pub fn valid_address(address: &str) -> bool {
    let n = address.strip_prefix("\\\\.\\").unwrap_or(address);
    n.strip_prefix("COM")
        .is_some_and(|d| !d.is_empty() && d.chars().all(|c| c.is_ascii_digit()))
}

/// Is `id` safe as a file stem?
pub fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

pub fn port_file_json(address: &str, board: Board, pid: u32, identify_as_arduino: bool) -> String {
    let mut v = json!({"address": address, "board": board.as_str(), "pid": pid});
    // Only written when on, so a default (off) port file has no trace of the opt-in.
    if identify_as_arduino {
        v["identify_as_arduino"] = Value::Bool(true);
    }
    v.to_string()
}

/// Parse the content of a port file; `id` is the file stem.
pub fn parse_port_file(id: &str, content: &str) -> Option<PortEntry> {
    let v: Value = serde_json::from_str(content).ok()?;
    let address = v.get("address")?.as_str()?.to_string();
    if address.is_empty() || !valid_id(id) || !valid_address(&address) {
        return None;
    }
    Some(PortEntry {
        id: id.to_string(),
        address,
        board: Board::parse(v.get("board")?.as_str()?)?,
        pid: u32::try_from(v.get("pid")?.as_u64()?).ok()?,
        identify_as_arduino: v.get("identify_as_arduino").and_then(Value::as_bool) == Some(true),
    })
}

/// App side: write `<dir>/<id>.json`.
pub fn write_port(
    dir: &Path,
    id: &str,
    address: &str,
    board: Board,
    pid: u32,
    identify_as_arduino: bool,
) -> std::io::Result<()> {
    if !valid_id(id) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "bad id",
        ));
    }
    std::fs::create_dir_all(dir)?;
    let tmp = dir.join(format!(".{id}.tmp"));
    std::fs::write(
        &tmp,
        port_file_json(address, board, pid, identify_as_arduino),
    )?;
    std::fs::rename(tmp, dir.join(format!("{id}.json")))
}

/// App side: remove the port file (missing is fine).
pub fn remove_port(dir: &Path, id: &str) -> std::io::Result<()> {
    match std::fs::remove_file(dir.join(format!("{id}.json"))) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

const MAX_FILE: u64 = 4096;

/// Read a regular file of at most `MAX_FILE` bytes; never follows symlinks.
fn read_small(p: &Path) -> Option<String> {
    use std::io::Read;
    let m = std::fs::symlink_metadata(p).ok()?;
    if !m.is_file() || m.len() > MAX_FILE {
        return None;
    }
    let mut buf = Vec::new();
    std::fs::File::open(p)
        .ok()?
        .take(MAX_FILE)
        .read_to_end(&mut buf)
        .ok()?;
    String::from_utf8(buf).ok()
}

/// Read all valid entries sorted by id; entries whose owner is dead are deleted and skipped.
pub fn read_ports(dir: &Path, alive: &dyn Fn(u32) -> bool) -> Vec<PortEntry> {
    let mut out = Vec::new();
    let Ok(rd) = std::fs::read_dir(dir) else {
        return out;
    };
    for e in rd.flatten() {
        let p = e.path();
        if p.extension().and_then(|x| x.to_str()) != Some("json") {
            continue;
        }
        let Some(id) = p.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        let Some(content) = read_small(&p) else {
            continue;
        };
        let Some(entry) = parse_port_file(id, &content) else {
            continue;
        };
        if alive(entry.pid) {
            out.push(entry);
        } else {
            let _ = std::fs::remove_file(&p);
        }
    }
    out.sort_by(|a, b| a.id.cmp(&b.id));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A serial device that passes `valid_address` on this platform.
    #[cfg(unix)]
    const DEV: &str = "/dev/null";
    #[cfg(not(unix))]
    const DEV: &str = "COM3";

    /// Swap the unix device path in a literal for this platform's.
    fn dev(s: &str) -> String {
        s.replace("/dev/null", DEV)
    }

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("pbd-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn dir_override_wins() {
        assert_eq!(
            default_dir(Some("/x"), None, None, Some("/h")),
            Some(PathBuf::from("/x"))
        );
        assert!(default_dir(None, None, None, Some("/h"))
            .unwrap()
            .starts_with("/h"));
        assert_eq!(default_dir(None, None, None, None), None);
        assert!(default_dir(None, Some("rel"), None, Some("/h"))
            .unwrap()
            .starts_with("/h"));
        #[cfg(all(unix, not(target_os = "macos")))]
        assert_eq!(
            default_dir(None, Some("/xdg"), None, Some("/h")),
            Some(PathBuf::from("/xdg/pinboard/ports"))
        );
    }

    #[test]
    fn parse_valid_and_invalid() {
        let e = parse_port_file(
            "a1",
            &dev(r#"{"address":"/dev/null","board":"mega2560","pid":7}"#),
        )
        .unwrap();
        assert_eq!((e.board, e.pid), (Board::Mega2560, 7));
        assert!(!e.identify_as_arduino, "absent flag means off");
        assert!(parse_port_file("a1", "not json").is_none());
        assert!(parse_port_file(
            "a1",
            &dev(r#"{"address":"/dev/null","board":"zx","pid":1}"#)
        )
        .is_none());
        assert!(parse_port_file("a1", r#"{"address":"","board":"uno","pid":1}"#).is_none());
        assert!(parse_port_file(
            "a/b",
            &dev(r#"{"address":"/dev/null","board":"uno","pid":1}"#)
        )
        .is_none());
        assert!(parse_port_file(
            "a",
            &dev(r#"{"address":"/dev/null","board":"uno","pid":-1}"#)
        )
        .is_none());
    }

    #[test]
    fn write_read_remove_and_prune_dead() {
        let d = tmp("rw");
        write_port(&d, "live", DEV, Board::Uno, 100, false).unwrap();
        write_port(&d, "dead", DEV, Board::Uno, 200, false).unwrap();
        std::fs::write(d.join("junk.json"), "{").unwrap();
        let got = read_ports(&d, &|pid| pid == 100);
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].id, "live");
        assert!(!d.join("dead.json").exists());
        remove_port(&d, "live").unwrap();
        remove_port(&d, "live").unwrap();
        assert!(read_ports(&d, &|_| true).is_empty());
        assert!(write_port(&d, "../x", "/p", Board::Uno, 1, false).is_err());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn identify_flag_roundtrip_and_off_file_is_unchanged() {
        // OFF: the file is byte-identical to what older builds wrote.
        assert_eq!(
            port_file_json("/dev/x", Board::Uno, 7, false),
            r#"{"address":"/dev/x","board":"uno","pid":7}"#
        );
        assert_eq!(
            port_file_json(DEV, Board::Uno, 7, true),
            dev(r#"{"address":"/dev/null","board":"uno","identify_as_arduino":true,"pid":7}"#)
        );
        let on = parse_port_file("a", &port_file_json(DEV, Board::Uno, 7, true)).unwrap();
        assert!(on.identify_as_arduino);
        // Anything but a literal true is off.
        for v in ["false", "1", "\"true\"", "null"] {
            let j =
                format!(r#"{{"address":"{DEV}","board":"uno","pid":1,"identify_as_arduino":{v}}}"#);
            assert!(
                !parse_port_file("a", &j).unwrap().identify_as_arduino,
                "{v}"
            );
        }
    }

    #[test]
    fn usb_ids() {
        assert_eq!(Board::Uno.pid(), "0x0043");
        assert_eq!(Board::Mega2560.pid(), "0x0042");
    }

    #[cfg(unix)]
    #[test]
    fn address_validation() {
        let j = |a: &str| format!(r#"{{"address":"{a}","board":"uno","pid":1}}"#);
        assert!(parse_port_file("a", &j("/dev/null")).is_some());
        assert!(parse_port_file("a", &j("/etc/passwd")).is_none());
        assert!(parse_port_file("a", &j("/nonexistent/zz")).is_none());
        assert!(parse_port_file("a", &j("dev/null")).is_none());
        let d = tmp("addr");
        std::fs::create_dir_all(&d).unwrap();
        let reg = d.join("reg");
        std::fs::write(&reg, "x").unwrap();
        let l1 = d.join("l1");
        let l2 = d.join("l2");
        std::os::unix::fs::symlink("/dev/null", &l1).unwrap();
        std::os::unix::fs::symlink(&reg, &l2).unwrap();
        assert!(parse_port_file("a", &j(l1.to_str().unwrap())).is_some());
        assert!(parse_port_file("a", &j(l2.to_str().unwrap())).is_none());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[cfg(unix)]
    #[test]
    fn hostile_files_ignored_fast() {
        let d = tmp("hostile");
        std::fs::create_dir_all(&d).unwrap();
        std::os::unix::fs::symlink("/dev/zero", d.join("z.json")).unwrap();
        std::fs::write(d.join("big.json"), vec![b' '; 1 << 20]).unwrap();
        write_port(&d, "ok", "/dev/null", Board::Uno, 1, false).unwrap();
        let t = std::time::Instant::now();
        let got = read_ports(&d, &|_| true);
        assert!(t.elapsed() < std::time::Duration::from_secs(1));
        assert_eq!(got.len(), 1);
        let _ = std::fs::remove_dir_all(&d);
    }
}
