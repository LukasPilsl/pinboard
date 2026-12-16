//! Install the Pinboard platform folder into a sketchbook (no root, no package index).
use std::path::{Path, PathBuf};

const PLATFORM_TXT: &str = include_str!("../platform/platform.txt");
const BOARDS_TXT: &str = include_str!("../platform/boards.txt");

fn platform_name(txt: &str) -> Option<&str> {
    txt.lines()
        .find_map(|l| l.strip_prefix("name="))
        .map(str::trim)
}

fn write_atomic(dst: &Path, data: &[u8]) -> std::io::Result<()> {
    let tmp = dst.with_extension("tmp-pinboard");
    std::fs::write(&tmp, data)?;
    std::fs::rename(tmp, dst)
}

fn refuse(msg: String) -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::AlreadyExists, msg)
}

/// Err if `dir` holds anything that is not ours: an unreadable or foreign platform.txt,
/// a foreign boards.txt, or unknown files in the folder or its bin/.
fn check_not_foreign(dir: &Path) -> std::io::Result<()> {
    match std::fs::read(dir.join("platform.txt")) {
        Ok(b) => {
            let txt = String::from_utf8_lossy(&b);
            if platform_name(&txt) != platform_name(PLATFORM_TXT) {
                return Err(refuse(format!(
                    "{} already contains a different platform; refusing to overwrite",
                    dir.display()
                )));
            }
            return Ok(());
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => {
            return Err(refuse(format!(
                "cannot read {}/platform.txt ({e}); refusing to touch it",
                dir.display()
            )))
        }
    }
    // No platform.txt: tolerate only leftovers of an interrupted install of ours.
    let entries = match std::fs::read_dir(dir) {
        Ok(r) => r,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
    };
    let foreign = || refuse(format!("{} holds foreign files; refusing", dir.display()));
    for ent in entries {
        let ent = ent?;
        match ent.file_name().to_string_lossy().as_ref() {
            "platform.tmp-pinboard" => {}
            "boards.txt" | "boards.tmp-pinboard" => {
                if std::fs::read(ent.path())? != BOARDS_TXT.as_bytes() {
                    return Err(foreign());
                }
            }
            "bin" => {
                for f in std::fs::read_dir(ent.path())? {
                    let n = f?.file_name();
                    // `.pinboard-discovery.tmp`: temp name of the pre-0.1 installer.
                    if n != "pinboard-discovery"
                        && n != "pinboard-discovery.tmp-pinboard"
                        && n != ".pinboard-discovery.tmp"
                    {
                        return Err(foreign());
                    }
                }
            }
            _ => return Err(foreign()),
        }
    }
    Ok(())
}

/// Monitor tool location below the sketchbook (version must match `pluggable_monitor.required`).
pub const MONITOR_DIR: &str = "hardware/pinboard/tools/pinboard-monitor/0.1.0";

fn copy_exec(src: &Path, dst: &Path) -> std::io::Result<()> {
    let same = matches!((src.canonicalize(), dst.canonicalize()), (Ok(a), Ok(b)) if a == b);
    if same {
        return Ok(());
    }
    let tmp = dst.with_extension("tmp-pinboard");
    std::fs::copy(src, &tmp)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o755))?;
    }
    std::fs::rename(&tmp, dst)
}

/// Writes `<sketchbook>/hardware/pinboard/avr/{platform.txt,boards.txt,bin/pinboard-discovery}`.
/// `discovery_bin` is the compiled discovery executable to copy. Returns the platform dir.
/// Safe to call repeatedly, also with the already installed binary as the source.
/// Refuses to touch a platform folder that belongs to something else.
pub fn install(
    sketchbook: &Path,
    discovery_bin: &Path,
    monitor_bin: &Path,
) -> std::io::Result<PathBuf> {
    let dir = sketchbook.join("hardware/pinboard/avr");
    check_not_foreign(&dir)?;
    std::fs::create_dir_all(dir.join("bin"))?;
    copy_exec(discovery_bin, &dir.join("bin/pinboard-discovery"))?;
    // The monitor is a tool of the `pinboard` package (hardware/pinboard/tools/<name>/<ver>/),
    // which is how a platform without a package index can bind a monitor to a protocol.
    let tool = sketchbook.join(MONITOR_DIR);
    std::fs::create_dir_all(&tool)?;
    copy_exec(monitor_bin, &tool.join("pinboard-monitor"))?;
    write_atomic(&dir.join("platform.txt"), PLATFORM_TXT.as_bytes())?;
    write_atomic(&dir.join("boards.txt"), BOARDS_TXT.as_bytes())?;
    Ok(dir)
}

/// Removes what `install` created (only if the platform marker matches), plus the
/// `pinboard` and `hardware` parents when they end up empty. Nothing else is touched.
pub fn uninstall(sketchbook: &Path) -> std::io::Result<()> {
    let hw = sketchbook.join("hardware");
    let dir = hw.join("pinboard/avr");
    match std::fs::read(dir.join("platform.txt")) {
        Ok(b) => {
            if platform_name(&String::from_utf8_lossy(&b)) != platform_name(PLATFORM_TXT) {
                return Err(refuse(
                    "platform folder belongs to something else; not removing".into(),
                ));
            }
        }
        // Nothing of ours to remove.
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
    }
    for f in [
        "bin/pinboard-discovery",
        "bin/pinboard-discovery.tmp-pinboard",
        "bin/.pinboard-discovery.tmp",
        "platform.txt",
        "platform.tmp-pinboard",
        "boards.txt",
        "boards.tmp-pinboard",
    ] {
        match std::fs::remove_file(dir.join(f)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
            _ => {}
        }
    }
    let tool = sketchbook.join(MONITOR_DIR);
    for f in ["pinboard-monitor", "pinboard-monitor.tmp-pinboard"] {
        match std::fs::remove_file(tool.join(f)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
            _ => {}
        }
    }
    // remove_dir only succeeds on empty directories.
    for d in [
        tool.clone(),
        hw.join("pinboard/tools/pinboard-monitor"),
        hw.join("pinboard/tools"),
        dir.join("bin"),
        dir.clone(),
        hw.join("pinboard"),
        hw,
    ] {
        let _ = std::fs::remove_dir(d);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(n: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("pbd-{n}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn installs_layout_and_is_idempotent() {
        let d = tmp("inst");
        let fake = d.join("fake");
        std::fs::write(&fake, "binary-bytes").unwrap();
        let sk = d.join("sk");
        let p = install(&sk, &fake, &fake).unwrap();
        let bin = p.join("bin/pinboard-discovery");
        assert!(p.join("platform.txt").is_file() && p.join("boards.txt").is_file());
        install(&sk, &fake, &fake).unwrap();
        assert_eq!(std::fs::metadata(&bin).unwrap().len(), 12);
        // source is the installed copy itself
        install(&sk, &bin, &fake).unwrap();
        assert_eq!(std::fs::read(&bin).unwrap(), b"binary-bytes");
        assert!(!p.join("bin/pinboard-discovery.tmp-pinboard").exists());
        let mon = sk.join(MONITOR_DIR).join("pinboard-monitor");
        assert_eq!(std::fs::read(&mon).unwrap(), b"binary-bytes");
        install(&sk, &fake, &mon).unwrap();
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn installed_boards_txt_has_no_usb_ids_in_any_mode() {
        let d = tmp("nousb");
        let fake = d.join("fake");
        std::fs::write(&fake, "x").unwrap();
        let p = install(&d.join("sk"), &fake, &fake).unwrap();
        let b = std::fs::read_to_string(p.join("boards.txt")).unwrap();
        let active: Vec<&str> = b
            .lines()
            .filter(|l| !l.trim_start().starts_with('#'))
            .collect();
        assert_eq!(
            active,
            ["pinboard.name=Pinboard (virtual, use Arduino AVR boards)"]
        );
        let all = b.to_lowercase();
        assert!(!all.contains(".vid") && !all.contains(".pid") && !all.contains("0x2341"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn refuses_foreign_platform() {
        let d = tmp("foreign");
        let fake = d.join("fake");
        std::fs::write(&fake, "x").unwrap();
        let dir = d.join("sk/hardware/pinboard/avr");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("platform.txt"), "name=Someone Else\n").unwrap();
        let e = install(&d.join("sk"), &fake, &fake).unwrap_err();
        assert_eq!(e.kind(), std::io::ErrorKind::AlreadyExists);
        assert_eq!(
            std::fs::read_to_string(dir.join("platform.txt")).unwrap(),
            "name=Someone Else\n"
        );
        assert!(uninstall(&d.join("sk")).is_err());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn refuses_invalid_utf8_platform_and_foreign_boards() {
        let d = tmp("utf8");
        let fake = d.join("fake");
        std::fs::write(&fake, "x").unwrap();
        let sk = d.join("sk");
        let dir = sk.join("hardware/pinboard/avr");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("platform.txt"), b"\xff\xfe").unwrap();
        assert!(install(&sk, &fake, &fake).is_err());
        assert!(uninstall(&sk).is_err());
        assert_eq!(
            std::fs::read(dir.join("platform.txt")).unwrap(),
            b"\xff\xfe"
        );
        assert!(!dir.join("boards.txt").exists() && !dir.join("bin").exists());
        // foreign boards.txt without platform.txt
        std::fs::remove_file(dir.join("platform.txt")).unwrap();
        std::fs::write(dir.join("boards.txt"), "mine\n").unwrap();
        assert!(install(&sk, &fake, &fake).is_err());
        assert_eq!(std::fs::read(dir.join("boards.txt")).unwrap(), b"mine\n");
        std::fs::remove_file(dir.join("boards.txt")).unwrap();
        // foreign bin/ content
        std::fs::create_dir_all(dir.join("bin")).unwrap();
        std::fs::write(dir.join("bin/tool"), "t").unwrap();
        assert!(install(&sk, &fake, &fake).is_err());
        assert!(dir.join("bin/tool").is_file());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn accepts_leftover_tmp_of_old_install() {
        let d = tmp("oldtmp");
        let fake = d.join("fake");
        std::fs::write(&fake, "x").unwrap();
        let sk = d.join("sk");
        let dir = sk.join("hardware/pinboard/avr");
        std::fs::create_dir_all(dir.join("bin")).unwrap();
        // interrupted install by the old installer: no platform.txt, only the temp copy
        std::fs::write(dir.join("bin/.pinboard-discovery.tmp"), "partial").unwrap();
        install(&sk, &fake, &fake).unwrap();
        assert!(dir.join("platform.txt").is_file());
        uninstall(&sk).unwrap();
        assert!(!sk.join("hardware").exists());
        // the same leftover next to a foreign file is still refused
        std::fs::create_dir_all(dir.join("bin")).unwrap();
        std::fs::write(dir.join("bin/.pinboard-discovery.tmp"), "partial").unwrap();
        std::fs::write(dir.join("bin/tool"), "t").unwrap();
        assert!(install(&sk, &fake, &fake).is_err());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn uninstall_removes_only_ours() {
        let d = tmp("uninst");
        let fake = d.join("fake");
        std::fs::write(&fake, "x").unwrap();
        let sk = d.join("sk");
        install(&sk, &fake, &fake).unwrap();
        uninstall(&sk).unwrap();
        assert!(!sk.join("hardware").exists());
        assert!(sk.exists());
        // other content is preserved
        install(&sk, &fake, &fake).unwrap();
        std::fs::create_dir_all(sk.join("hardware/other")).unwrap();
        std::fs::write(sk.join("hardware/pinboard/keep.txt"), "k").unwrap();
        uninstall(&sk).unwrap();
        assert!(sk.join("hardware/other").is_dir());
        assert!(sk.join("hardware/pinboard/keep.txt").is_file());
        assert!(!sk.join("hardware/pinboard/avr").exists());
        uninstall(&sk).unwrap();
        let _ = std::fs::remove_dir_all(&d);
    }
}
