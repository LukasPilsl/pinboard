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

/// Writes `<sketchbook>/hardware/pinboard/avr/{platform.txt,boards.txt,bin/pinboard-discovery}`.
/// `discovery_bin` is the compiled discovery executable to copy. Returns the platform dir.
/// Safe to call repeatedly, also with the already installed binary as the source.
/// Refuses to touch a platform folder that belongs to something else.
pub fn install(sketchbook: &Path, discovery_bin: &Path) -> std::io::Result<PathBuf> {
    let dir = sketchbook.join("hardware/pinboard/avr");
    let ours = platform_name(PLATFORM_TXT);
    if let Ok(existing) = std::fs::read_to_string(dir.join("platform.txt")) {
        if platform_name(&existing) != ours {
            return Err(std::io::Error::new(
                std::io::ErrorKind::AlreadyExists,
                format!(
                    "{} already contains a different platform; refusing to overwrite",
                    dir.display()
                ),
            ));
        }
    }
    std::fs::create_dir_all(dir.join("bin"))?;
    let dst = dir.join("bin/pinboard-discovery");
    let same = matches!(
        (discovery_bin.canonicalize(), dst.canonicalize()),
        (Ok(a), Ok(b)) if a == b
    );
    if !same {
        let tmp = dir.join("bin/.pinboard-discovery.tmp");
        std::fs::copy(discovery_bin, &tmp)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o755))?;
        }
        std::fs::rename(&tmp, &dst)?;
    }
    write_atomic(&dir.join("platform.txt"), PLATFORM_TXT.as_bytes())?;
    write_atomic(&dir.join("boards.txt"), BOARDS_TXT.as_bytes())?;
    Ok(dir)
}

/// Removes what `install` created (only if the platform marker matches), plus the
/// `pinboard` and `hardware` parents when they end up empty. Nothing else is touched.
pub fn uninstall(sketchbook: &Path) -> std::io::Result<()> {
    let hw = sketchbook.join("hardware");
    let dir = hw.join("pinboard/avr");
    let Ok(existing) = std::fs::read_to_string(dir.join("platform.txt")) else {
        return Ok(());
    };
    if platform_name(&existing) != platform_name(PLATFORM_TXT) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::AlreadyExists,
            "platform folder belongs to something else; not removing",
        ));
    }
    for f in [
        "bin/pinboard-discovery",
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
    // remove_dir only succeeds on empty directories.
    for d in [dir.join("bin"), dir.clone(), hw.join("pinboard"), hw] {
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
        let p = install(&sk, &fake).unwrap();
        let bin = p.join("bin/pinboard-discovery");
        assert!(p.join("platform.txt").is_file() && p.join("boards.txt").is_file());
        install(&sk, &fake).unwrap();
        assert_eq!(std::fs::metadata(&bin).unwrap().len(), 12);
        // source is the installed copy itself
        install(&sk, &bin).unwrap();
        assert_eq!(std::fs::read(&bin).unwrap(), b"binary-bytes");
        assert!(!p.join("bin/.pinboard-discovery.tmp").exists());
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
        let e = install(&d.join("sk"), &fake).unwrap_err();
        assert_eq!(e.kind(), std::io::ErrorKind::AlreadyExists);
        assert_eq!(
            std::fs::read_to_string(dir.join("platform.txt")).unwrap(),
            "name=Someone Else\n"
        );
        assert!(uninstall(&d.join("sk")).is_err());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn uninstall_removes_only_ours() {
        let d = tmp("uninst");
        let fake = d.join("fake");
        std::fs::write(&fake, "x").unwrap();
        let sk = d.join("sk");
        install(&sk, &fake).unwrap();
        uninstall(&sk).unwrap();
        assert!(!sk.join("hardware").exists());
        assert!(sk.exists());
        // other content is preserved
        install(&sk, &fake).unwrap();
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
