//! Tiny settings file remembering the last project and hex path. No dependency beyond serde.
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub project_path: Option<String>,
    pub hex_path: Option<String>,
}

/// `<config dir>/pinboard/settings.json`: `PINBOARD_CONFIG_DIR`, else `%APPDATA%`,
/// `~/Library/Application Support` (macOS) or `$XDG_CONFIG_HOME` / `~/.config`.
pub fn settings_path() -> Option<PathBuf> {
    if let Some(d) = std::env::var_os("PINBOARD_CONFIG_DIR") {
        return Some(PathBuf::from(d).join("settings.json"));
    }
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let base = if cfg!(windows) {
        std::env::var_os("APPDATA").map(PathBuf::from)
    } else if cfg!(target_os = "macos") {
        home.map(|h| h.join("Library").join("Application Support"))
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| home.map(|h| h.join(".config")))
    };
    base.map(|b| b.join("pinboard").join("settings.json"))
}

/// Missing, unreadable, oversized or corrupt files give the defaults.
pub fn load(path: &Path) -> Settings {
    match std::fs::metadata(path) {
        Ok(m) if m.len() <= 64 * 1024 => {}
        _ => return Settings::default(),
    }
    std::fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

/// Atomic: write `<file>.tmp`, then rename over the target.
pub fn save(path: &Path, s: &Settings) -> Result<(), String> {
    let text = serde_json::to_string_pretty(s).map_err(|e| e.to_string())?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let mut tmp = path.as_os_str().to_os_string();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    std::fs::write(&tmp, text).map_err(|e| format!("{}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, path).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        format!("{}: {e}", path.display())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_and_corrupt() {
        let d = std::env::temp_dir().join(format!("pinboard_settings_rt_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let p = d.join("sub").join("settings.json");
        assert_eq!(load(&p), Settings::default());
        let s = Settings {
            project_path: Some("a.json".into()),
            hex_path: Some("b.hex".into()),
        };
        save(&p, &s).unwrap();
        assert_eq!(load(&p), s);
        assert!(!p.with_file_name("settings.json.tmp").exists());
        std::fs::write(&p, "{ not json").unwrap();
        assert_eq!(load(&p), Settings::default());
        std::fs::write(&p, "[1,2]").unwrap();
        assert_eq!(load(&p), Settings::default());
        std::fs::write(&p, vec![b'x'; 100_000]).unwrap();
        assert_eq!(load(&p), Settings::default());
        let _ = std::fs::remove_dir_all(&d);
    }
}
