//! VS Code-style project folders: `<Name>/<Name>.pinboard` + `schematic.json` + user sources.
//! UI-independent. See `docs/project-format.md`.

use crate::project::Project;
use crate::state::push_recent;
use crate::toolchain::sketch::{read_text, sanitize_name, write_atomic};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub const FORMAT_VERSION: u32 = 1;
pub const PROJECT_EXT: &str = "pinboard";
pub const SCHEMATIC_FILE: &str = "schematic.json";
pub const BUILD_DIR: &str = "build";
const SOURCE_EXTS: [&str; 4] = ["ino", "c", "h", "cpp"];
const MAX_META_BYTES: u64 = 2 * 1024 * 1024;

#[derive(Debug)]
pub enum ProjectFolderError {
    InvalidName(String),
    Exists(PathBuf),
    NotFound(PathBuf),
    NoProjectFile(PathBuf),
    MultipleProjectFiles(Vec<PathBuf>),
    NewerFormat { found: u32, supported: u32 },
    BadFile(String),
    PathEscapes(String),
    Io(String),
}

impl std::fmt::Display for ProjectFolderError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        use ProjectFolderError::*;
        match self {
            InvalidName(n) => write!(
                f,
                "invalid project name {n:?}: use letters, digits, '_' and '-' (max 63)"
            ),
            Exists(p) => write!(f, "{} already exists", p.display()),
            NotFound(p) => write!(f, "{} not found", p.display()),
            NoProjectFile(p) => write!(f, "no .{PROJECT_EXT} file in {}", p.display()),
            MultipleProjectFiles(v) => write!(
                f,
                "{} .{PROJECT_EXT} files found ({}); keep only one",
                v.len(),
                v.iter()
                    .filter_map(|p| p.file_name())
                    .map(|n| n.to_string_lossy().into_owned())
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            NewerFormat { found, supported } => write!(
                f,
                "project format version {found} is newer than this app supports ({supported}); update Pinboard"
            ),
            BadFile(m) => write!(f, "{m}"),
            PathEscapes(p) => write!(f, "{p:?} is outside the project folder"),
            Io(m) => write!(f, "{m}"),
        }
    }
}

impl std::error::Error for ProjectFolderError {}

fn io<T>(r: std::io::Result<T>, what: &Path) -> Result<T, ProjectFolderError> {
    r.map_err(|e| ProjectFolderError::Io(format!("{}: {e}", what.display())))
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SimSettings {
    pub speed: f64,
}

impl Default for SimSettings {
    fn default() -> Self {
        SimSettings { speed: 1.0 }
    }
}

/// Contents of `<Name>.pinboard`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProjectMeta {
    pub format_version: u32,
    pub name: String,
    #[serde(default)]
    pub description: String,
    /// `uno` or `mega2560`.
    pub controller: String,
    #[serde(default)]
    pub simulation: SimSettings,
    /// `None` = the user was never asked.
    #[serde(default)]
    pub program_mode_enabled: Option<bool>,
    /// Unix seconds.
    #[serde(default)]
    pub created: u64,
    #[serde(default)]
    pub modified: u64,
}

/// Open project folder handle.
#[derive(Debug, Clone)]
pub struct ProjectFolder {
    dir: PathBuf,
    file: PathBuf,
    pub meta: ProjectMeta,
    /// Folder or file name differs from `meta.name` (copied/renamed folder); repaired on save.
    name_stale: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceFile {
    /// Path relative to the project folder, `/`-separated.
    pub path: String,
}

fn validate_controller(c: &str) -> Result<(), ProjectFolderError> {
    if matches!(c, "uno" | "mega2560") {
        Ok(())
    } else {
        Err(ProjectFolderError::BadFile(format!(
            "unknown controller {c:?} (expected uno or mega2560)"
        )))
    }
}

fn valid_name(name: &str) -> Result<String, ProjectFolderError> {
    sanitize_name(name).map_err(|_| ProjectFolderError::InvalidName(name.to_string()))
}

fn controller_board(controller: &str) -> &str {
    if controller == "mega2560" {
        "mega2560"
    } else {
        "uno"
    }
}

fn pinboard_files(dir: &Path) -> Result<Vec<PathBuf>, ProjectFolderError> {
    let mut v = Vec::new();
    for e in io(fs::read_dir(dir), dir)? {
        let p = io(e, dir)?.path();
        if p.is_file()
            && p.extension()
                .and_then(|x| x.to_str())
                .is_some_and(|x| x.eq_ignore_ascii_case(PROJECT_EXT))
        {
            v.push(p);
        }
    }
    v.sort();
    Ok(v)
}

fn is_source(p: &Path) -> bool {
    p.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| SOURCE_EXTS.contains(&e.to_ascii_lowercase().as_str()))
}

/// True when `b` is `a` with only the letter case of the last component changed, and `b`
/// exists only as an alias of `a` (case-insensitive filesystem). Call only when `b` exists.
/// On a case-sensitive filesystem a second entry with `b`'s exact name is a real collision.
fn is_case_alias(a: &Path, b: &Path) -> bool {
    let (Some(pa), Some(pb)) = (a.parent(), b.parent()) else {
        return false;
    };
    let (Some(na), Some(nb)) = (
        a.file_name().and_then(|s| s.to_str()),
        b.file_name().and_then(|s| s.to_str()),
    ) else {
        return false;
    };
    if pa != pb || na == nb || !na.eq_ignore_ascii_case(nb) {
        return false;
    }
    !fs::read_dir(pa).is_ok_and(|rd| rd.flatten().any(|e| e.file_name() == nb))
}

/// Main sketch of a new project (Arduino requires `<folder>/<folder>.ino`).
const STARTER_SKETCH: &str = "void setup() {\n  // put your setup code here, to run once:\n\n}\n\nvoid loop() {\n  // put your main code here, to run repeatedly:\n\n}\n";

impl ProjectFolder {
    /// Creates `<parent>/<name>/` with `<name>.pinboard`, an empty `schematic.json` and a starter `<name>.ino`.
    pub fn create(
        parent: &Path,
        name: &str,
        description: &str,
        controller: &str,
    ) -> Result<ProjectFolder, ProjectFolderError> {
        let name = valid_name(name)?;
        validate_controller(controller)?;
        let dir = parent.join(&name);
        if dir.exists() {
            return Err(ProjectFolderError::Exists(dir));
        }
        io(fs::create_dir_all(parent), parent)?;
        io(fs::create_dir(&dir), &dir)?;
        let now = now_secs();
        let p = ProjectFolder {
            file: dir.join(format!("{name}.{PROJECT_EXT}")),
            dir,
            meta: ProjectMeta {
                format_version: FORMAT_VERSION,
                name,
                description: description.to_string(),
                controller: controller.to_string(),
                simulation: SimSettings::default(),
                program_mode_enabled: None,
                created: now,
                modified: now,
            },
            name_stale: false,
        };
        let sch = {
            let mut d = Project::default();
            d.board = controller_board(controller).into();
            d
        };
        let built = p
            .save_schematic(&sch)
            .and_then(|_| p.write_source(&format!("{}.ino", p.meta.name), STARTER_SKETCH))
            .and_then(|_| p.write_meta());
        if let Err(e) = built {
            // Do not leave a half-made project folder behind.
            let _ = fs::remove_dir_all(p.dir());
            return Err(e);
        }
        Ok(p)
    }

    /// Opens a `.pinboard` file or a project folder.
    pub fn open(path: &Path) -> Result<ProjectFolder, ProjectFolderError> {
        if !path.exists() {
            return Err(ProjectFolderError::NotFound(path.to_path_buf()));
        }
        let (dir, file) = if path.is_dir() {
            let mut files = pinboard_files(path)?;
            match files.len() {
                0 => return Err(ProjectFolderError::NoProjectFile(path.to_path_buf())),
                1 => (path.to_path_buf(), files.remove(0)),
                _ => return Err(ProjectFolderError::MultipleProjectFiles(files)),
            }
        } else {
            let dir = path.parent().unwrap_or(Path::new(".")).to_path_buf();
            let files = pinboard_files(&dir)?;
            if files.len() > 1 {
                return Err(ProjectFolderError::MultipleProjectFiles(files));
            }
            (dir, path.to_path_buf())
        };
        let len = io(fs::metadata(&file), &file)?.len();
        if len > MAX_META_BYTES {
            return Err(ProjectFolderError::BadFile(format!(
                "{}: file is too large",
                file.display()
            )));
        }
        let text = io(fs::read_to_string(&file), &file)?;
        let bad = |e: String| ProjectFolderError::BadFile(format!("{}: {e}", file.display()));
        let v: serde_json::Value = serde_json::from_str(&text).map_err(|e| bad(e.to_string()))?;
        let ver = v
            .get("format_version")
            .and_then(|x| x.as_u64())
            .ok_or_else(|| bad("missing format_version".into()))?;
        if ver > u64::from(FORMAT_VERSION) {
            return Err(ProjectFolderError::NewerFormat {
                // Oversized values saturate; they are still reported as newer.
                found: u32::try_from(ver).unwrap_or(u32::MAX),
                supported: FORMAT_VERSION,
            });
        }
        let meta: ProjectMeta = serde_json::from_value(v).map_err(|e| bad(e.to_string()))?;
        validate_controller(&meta.controller)?;
        // NaN and infinities fail the range check too.
        if !(0.01..=10.0).contains(&meta.simulation.speed) {
            return Err(bad(format!(
                "simulation speed {} is outside 0.01..=10",
                meta.simulation.speed
            )));
        }
        let stem = file.file_stem().and_then(|s| s.to_str()).unwrap_or("");
        let dir_name = dir.file_name().and_then(|s| s.to_str()).unwrap_or("");
        let name_stale = meta.name != stem || meta.name != dir_name;
        Ok(ProjectFolder {
            dir,
            file,
            meta,
            name_stale,
        })
    }

    /// Converts a legacy single-file project (`Project::save` JSON) into a new project folder.
    pub fn import_legacy(
        legacy_file: &Path,
        parent: &Path,
        name: &str,
        controller: &str,
    ) -> Result<ProjectFolder, ProjectFolderError> {
        let (sch, _warn) = Project::load(legacy_file, controller_board(controller))
            .map_err(ProjectFolderError::BadFile)?;
        let p = ProjectFolder::create(parent, name, "", controller)?;
        p.save_schematic(&sch)?;
        Ok(p)
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }
    pub fn file(&self) -> &Path {
        &self.file
    }
    pub fn name(&self) -> &str {
        &self.meta.name
    }
    /// True when folder/file name differ from the stored name (will be repaired on save).
    pub fn name_is_stale(&self) -> bool {
        self.name_stale
    }
    pub fn build_dir(&self) -> PathBuf {
        self.dir.join(BUILD_DIR)
    }

    /// Directory the toolchain compiles. Arduino IDE rule: a folder holding `<Name>.ino`
    /// is a sketch and is compiled as a whole (all `.ino/.c/.h/.cpp` files in it).
    /// `None` when there is no main sketch file.
    pub fn sketch_dir(&self) -> Option<&Path> {
        self.sketch_file().map(|_| self.dir.as_path())
    }

    /// `<folder>/<folder name>.ino` if present (Arduino requires it to match the folder name).
    pub fn sketch_file(&self) -> Option<PathBuf> {
        let n = self.dir.file_name()?.to_str()?;
        let f = self.dir.join(format!("{n}.ino"));
        f.is_file().then_some(f)
    }

    /// Writes the metadata, repairing the stored name from the folder name when stale.
    pub fn save(&mut self) -> Result<(), ProjectFolderError> {
        if self.name_stale {
            if let Some(n) = self.dir.file_name().and_then(|s| s.to_str()) {
                if let Ok(n) = valid_name(n) {
                    let new_file = self.dir.join(format!("{n}.{PROJECT_EXT}"));
                    if new_file != self.file {
                        if new_file.exists() && !is_case_alias(&self.file, &new_file) {
                            return Err(ProjectFolderError::Exists(new_file));
                        }
                        io(fs::rename(&self.file, &new_file), &self.file)?;
                        self.file = new_file;
                    }
                    self.meta.name = n;
                    self.name_stale = false;
                }
            }
        }
        self.meta.modified = now_secs();
        self.write_meta()
    }

    fn write_meta(&self) -> Result<(), ProjectFolderError> {
        let mut m = self.meta.clone();
        m.format_version = FORMAT_VERSION;
        let s =
            serde_json::to_string_pretty(&m).map_err(|e| ProjectFolderError::Io(e.to_string()))?;
        io(write_atomic(&self.file, &s), &self.file)
    }

    /// Renames the folder and the `.pinboard` file and updates the stored name.
    pub fn rename(&mut self, new_name: &str) -> Result<(), ProjectFolderError> {
        let new_name = valid_name(new_name)?;
        let parent = self.dir.parent().unwrap_or(Path::new(".")).to_path_buf();
        let new_dir = parent.join(&new_name);
        if new_dir != self.dir && new_dir.exists() && !is_case_alias(&self.dir, &new_dir) {
            return Err(ProjectFolderError::Exists(new_dir));
        }
        let in_old = self.dir.join(format!("{new_name}.{PROJECT_EXT}"));
        let file_moved = in_old != self.file;
        if file_moved {
            if in_old.exists() && !is_case_alias(&self.file, &in_old) {
                return Err(ProjectFolderError::Exists(in_old));
            }
            io(fs::rename(&self.file, &in_old), &self.file)?;
        }
        if new_dir != self.dir {
            if let Err(e) = fs::rename(&self.dir, &new_dir) {
                if file_moved {
                    let _ = fs::rename(&in_old, &self.file);
                }
                return Err(ProjectFolderError::Io(format!(
                    "{}: {e}",
                    self.dir.display()
                )));
            }
        }
        // The main sketch must follow the folder name (Arduino rule).
        let old_ino = new_dir.join(format!("{}.ino", self.meta.name));
        let new_ino = new_dir.join(format!("{new_name}.ino"));
        if old_ino != new_ino
            && old_ino.is_file()
            && (!new_ino.exists() || is_case_alias(&old_ino, &new_ino))
        {
            if let Err(e) = fs::rename(&old_ino, &new_ino) {
                eprintln!(
                    "warning: could not rename sketch {} to {}: {e}",
                    old_ino.display(),
                    new_ino.display()
                );
            }
        }
        self.file = new_dir.join(format!("{new_name}.{PROJECT_EXT}"));
        self.dir = new_dir;
        self.meta.name = new_name;
        self.name_stale = false;
        self.save()
    }

    pub fn load_schematic(&self) -> Result<(Project, Option<String>), ProjectFolderError> {
        let board = controller_board(&self.meta.controller);
        let path = self.dir.join(SCHEMATIC_FILE);
        if !path.exists() {
            let p = {
                let mut d = Project::default();
                d.board = board.into();
                d
            };
            return Ok((p, None));
        }
        Project::load(&path, board).map_err(ProjectFolderError::BadFile)
    }

    pub fn save_schematic(&self, p: &Project) -> Result<(), ProjectFolderError> {
        p.save(&self.dir.join(SCHEMATIC_FILE))
            .map_err(ProjectFolderError::Io)
    }

    /// Re-scans the disk: `.ino/.c/.h/.cpp` files, recursively, skipping `build/` and hidden dirs.
    pub fn list_sources(&self) -> Vec<SourceFile> {
        let mut out = Vec::new();
        scan(&self.dir, &self.dir, &mut out);
        out.sort_by(|a, b| a.path.cmp(&b.path));
        out
    }

    /// Resolves a relative path inside the project; rejects absolute paths, `..`, and symlink escapes.
    pub fn resolve(&self, rel: &str) -> Result<PathBuf, ProjectFolderError> {
        let esc = || ProjectFolderError::PathEscapes(rel.to_string());
        let rp = Path::new(rel);
        if rel.is_empty() || rp.is_absolute() {
            return Err(esc());
        }
        let mut full = self.dir.clone();
        for c in rp.components() {
            match c {
                Component::Normal(s) => full.push(s),
                _ => return Err(esc()),
            }
        }
        let root = io(fs::canonicalize(&self.dir), &self.dir)?;
        let mut probe = full.clone();
        while !probe.exists() {
            if !probe.pop() {
                return Err(esc());
            }
        }
        if !io(fs::canonicalize(&probe), &probe)?.starts_with(&root) {
            return Err(esc());
        }
        Ok(full)
    }

    fn check_source(rel: &str) -> Result<(), ProjectFolderError> {
        if is_source(Path::new(rel)) {
            Ok(())
        } else {
            Err(ProjectFolderError::BadFile(format!(
                "{rel:?}: not a source file (.ino, .c, .h, .cpp)"
            )))
        }
    }

    pub fn read_source(&self, rel: &str) -> Result<String, ProjectFolderError> {
        Self::check_source(rel)?;
        let p = self.resolve(rel)?;
        io(read_text(&p), &p)
    }

    pub fn write_source(&self, rel: &str, text: &str) -> Result<(), ProjectFolderError> {
        Self::check_source(rel)?;
        let p = self.resolve(rel)?;
        if let Some(parent) = p.parent() {
            io(fs::create_dir_all(parent), parent)?;
        }
        io(write_atomic(&p, text), &p)
    }

    /// Adds the `.pinboard` path to a recent list (most recent first, capped).
    pub fn push_recent(&self, list: &mut Vec<String>) {
        push_recent(list, &self.file.to_string_lossy());
    }
}

fn scan(root: &Path, dir: &Path, out: &mut Vec<SourceFile>) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        let name = e.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue;
        }
        let Ok(ft) = e.file_type() else { continue };
        if ft.is_dir() {
            if dir == root && name == BUILD_DIR {
                continue;
            }
            scan(root, &p, out);
        } else if ft.is_file() && is_source(&p) {
            if let Ok(rel) = p.strip_prefix(root) {
                let s: Vec<_> = rel
                    .components()
                    .map(|c| c.as_os_str().to_string_lossy())
                    .collect();
                out.push(SourceFile { path: s.join("/") });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static N: AtomicU64 = AtomicU64::new(0);

    fn tmp() -> PathBuf {
        let d = std::env::temp_dir().join(format!(
            "pinboard-pf-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn copy_dir(a: &Path, b: &Path) {
        fs::create_dir_all(b).unwrap();
        for e in fs::read_dir(a).unwrap().flatten() {
            let t = b.join(e.file_name());
            if e.path().is_dir() {
                copy_dir(&e.path(), &t);
            } else {
                fs::copy(e.path(), t).unwrap();
            }
        }
    }

    #[test]
    fn create_open_save_roundtrip() {
        let t = tmp();
        let mut p = ProjectFolder::create(&t, "Blink", "demo", "uno").unwrap();
        assert!(t.join("Blink/Blink.pinboard").is_file());
        assert!(t.join("Blink/schematic.json").is_file());
        assert_eq!(p.meta.program_mode_enabled, None);
        p.meta.program_mode_enabled = Some(true);
        p.meta.simulation.speed = 0.5;
        p.save().unwrap();
        for path in [t.join("Blink"), t.join("Blink/Blink.pinboard")] {
            let q = ProjectFolder::open(&path).unwrap();
            assert_eq!(q.meta.program_mode_enabled, Some(true));
            assert_eq!(q.meta.simulation.speed, 0.5);
            assert_eq!(q.meta.description, "demo");
            assert!(!q.name_is_stale());
        }
        let (sch, w) = p.load_schematic().unwrap();
        assert_eq!(sch.board, "uno");
        assert!(w.is_none());
        let m = ProjectFolder::create(&t, "Big", "", "mega2560").unwrap();
        assert_eq!(m.load_schematic().unwrap().0.board, "mega2560");
    }

    /// Ground parts survive a save to disk and a load; a hand-edited file with a malformed ground
    /// position is refused with a message naming the part and the field.
    #[test]
    fn schematic_with_ground_parts_round_trips_on_disk() {
        use crate::project::PlacedPart;
        let t = tmp();
        let f = ProjectFolder::create(&t, "Free", "", "uno").unwrap();
        let (mut sch, _) = f.load_schematic().unwrap();
        sch.components.push(PlacedPart::on_ground(
            "battery-9v1",
            "battery-9v",
            -25.4,
            76.2,
            crate::project::Rotation::R90,
        ));
        f.save_schematic(&sch).unwrap();
        let (back, _) = f.load_schematic().unwrap();
        assert_eq!(back.components, sch.components);
        let first = std::fs::read(t.join("Free/schematic.json")).unwrap();
        f.save_schematic(&back).unwrap();
        assert_eq!(std::fs::read(t.join("Free/schematic.json")).unwrap(), first);
        // Corrupt the saved position.
        let text = String::from_utf8(first)
            .unwrap()
            .replace("-25.4", "\"left\"");
        std::fs::write(t.join("Free/schematic.json"), text).unwrap();
        let e = f.load_schematic().unwrap_err().to_string();
        assert!(
            e.contains("invalid type") && e.contains("schematic.json") && e.contains("line"),
            "{e}"
        );
    }

    #[test]
    fn bad_names_and_existing() {
        let t = tmp();
        for n in ["", "a/b", "..", "a b", "-x", "con", "x\\y", "a.b"] {
            assert!(
                matches!(
                    ProjectFolder::create(&t, n, "", "uno"),
                    Err(ProjectFolderError::InvalidName(_))
                ),
                "{n}"
            );
        }
        assert!(ProjectFolder::create(&t, "ok", "", "arm").is_err());
        ProjectFolder::create(&t, "ok", "", "uno").unwrap();
        assert!(matches!(
            ProjectFolder::create(&t, "ok", "", "uno"),
            Err(ProjectFolderError::Exists(_))
        ));
    }

    #[test]
    fn rename_renames_folder_and_file() {
        let t = tmp();
        let mut p = ProjectFolder::create(&t, "A", "", "uno").unwrap();
        p.write_source("A.ino", "void setup(){}").unwrap();
        p.rename("B").unwrap();
        assert!(!t.join("A").exists());
        assert!(t.join("B/B.pinboard").is_file());
        assert_eq!(p.dir(), t.join("B"));
        assert!(t.join("B/B.ino").is_file() && !t.join("B/A.ino").exists());
        assert_eq!(ProjectFolder::open(&t.join("B")).unwrap().name(), "B");
        ProjectFolder::create(&t, "C", "", "uno").unwrap();
        assert!(matches!(p.rename("C"), Err(ProjectFolderError::Exists(_))));
        assert!(p.rename("bad name").is_err());
        assert_eq!(p.name(), "B");
    }

    #[test]
    fn copied_folder_opens_and_repairs_on_save() {
        let t = tmp();
        ProjectFolder::create(&t, "Orig", "", "uno").unwrap();
        copy_dir(&t.join("Orig"), &t.join("Copy"));
        let mut c = ProjectFolder::open(&t.join("Copy")).unwrap();
        assert!(c.name_is_stale());
        assert_eq!(c.name(), "Orig");
        c.save().unwrap();
        assert_eq!(c.name(), "Copy");
        assert!(t.join("Copy/Copy.pinboard").is_file());
        assert!(!t.join("Copy/Orig.pinboard").exists());
        assert!(!ProjectFolder::open(&t.join("Copy"))
            .unwrap()
            .name_is_stale());
    }

    #[test]
    fn zero_or_many_project_files() {
        let t = tmp();
        fs::create_dir_all(t.join("E")).unwrap();
        assert!(matches!(
            ProjectFolder::open(&t.join("E")),
            Err(ProjectFolderError::NoProjectFile(_))
        ));
        ProjectFolder::create(&t, "P", "", "uno").unwrap();
        fs::copy(t.join("P/P.pinboard"), t.join("P/Q.pinboard")).unwrap();
        let e = ProjectFolder::open(&t.join("P")).unwrap_err();
        assert!(matches!(e, ProjectFolderError::MultipleProjectFiles(_)));
        assert!(e.to_string().contains("2 .pinboard files"));
        assert!(ProjectFolder::open(&t.join("P/P.pinboard")).is_err());
        assert!(matches!(
            ProjectFolder::open(&t.join("missing")),
            Err(ProjectFolderError::NotFound(_))
        ));
    }

    #[test]
    fn newer_format_version_is_clear_error() {
        let t = tmp();
        let p = ProjectFolder::create(&t, "N", "", "uno").unwrap();
        let s = fs::read_to_string(p.file())
            .unwrap()
            .replace("\"format_version\": 1", "\"format_version\": 99");
        fs::write(p.file(), s).unwrap();
        let e = ProjectFolder::open(p.dir()).unwrap_err();
        assert!(matches!(
            e,
            ProjectFolderError::NewerFormat { found: 99, .. }
        ));
        assert!(e.to_string().contains("newer"));
        fs::write(p.file(), "{\"name\":\"N\"}").unwrap();
        assert!(ProjectFolder::open(p.dir()).is_err());
        fs::write(p.file(), "nope").unwrap();
        assert!(ProjectFolder::open(p.dir()).is_err());
    }

    #[test]
    fn pasted_sources_appear_and_build_is_ignored() {
        let t = tmp();
        let p = ProjectFolder::create(&t, "S", "", "uno").unwrap();
        // A new project starts with its main sketch.
        assert_eq!(p.list_sources().len(), 1);
        assert_eq!(p.sketch_file().unwrap(), p.dir().join("S.ino"));
        let d = p.dir();
        fs::remove_file(d.join("S.ino")).unwrap();
        assert!(p.sketch_dir().is_none());
        fs::write(d.join("S.ino"), "void setup(){}").unwrap();
        fs::write(d.join("util.c"), "").unwrap();
        fs::write(d.join("util.h"), "").unwrap();
        fs::write(d.join("notes.txt"), "").unwrap();
        fs::create_dir_all(d.join("build")).unwrap();
        fs::write(d.join("build/gen.c"), "").unwrap();
        fs::create_dir_all(d.join(".git")).unwrap();
        fs::write(d.join(".git/x.c"), "").unwrap();
        fs::create_dir_all(d.join("lib")).unwrap();
        fs::write(d.join("lib/a.cpp"), "").unwrap();
        let names: Vec<_> = p.list_sources().into_iter().map(|s| s.path).collect();
        assert_eq!(names, ["S.ino", "lib/a.cpp", "util.c", "util.h"]);
        assert_eq!(p.sketch_dir(), Some(d));
        assert_eq!(p.sketch_file().unwrap(), d.join("S.ino"));
        assert_eq!(p.build_dir(), d.join("build"));
    }

    #[test]
    fn source_read_write_and_traversal_guard() {
        let t = tmp();
        let p = ProjectFolder::create(&t, "T", "", "uno").unwrap();
        p.write_source("main.c", "int x;").unwrap();
        p.write_source("sub/f.h", "//h").unwrap();
        assert_eq!(p.read_source("main.c").unwrap(), "int x;");
        fs::write(t.join("secret.c"), "x").unwrap();
        for bad in [
            "../secret.c",
            "/etc/passwd.c",
            "sub/../../secret.c",
            "",
            "a.txt",
            "T.pinboard",
        ] {
            assert!(p.read_source(bad).is_err(), "{bad}");
            assert!(p.write_source(bad, "x").is_err(), "{bad}");
        }
        assert_eq!(fs::read_to_string(t.join("secret.c")).unwrap(), "x");
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&t, p.dir().join("link")).unwrap();
            assert!(p.read_source("link/secret.c").is_err());
            assert!(p.write_source("link/new.c", "x").is_err());
        }
    }

    /// Rewrites the `.pinboard` JSON in place.
    fn edit_meta(path: &Path, f: impl FnOnce(&mut serde_json::Value)) {
        let mut v: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap();
        f(&mut v);
        fs::write(path, v.to_string()).unwrap();
    }

    #[test]
    fn case_only_rename_renames_sketch() {
        let t = tmp();
        let mut p = ProjectFolder::create(&t, "abc", "", "uno").unwrap();
        p.write_source("abc.ino", "void setup(){}").unwrap();
        p.rename("ABC").unwrap();
        let names: Vec<String> = fs::read_dir(t.join("ABC"))
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert!(names.contains(&"ABC.ino".to_string()), "{names:?}");
        assert!(!names.contains(&"abc.ino".to_string()), "{names:?}");
    }

    #[test]
    fn case_only_rename_folder_and_file() {
        // Runs on both kinds of filesystem: APFS/NTFS see "Blink" and "blink" as one entry,
        // Linux sees two names. The result must be the same on both.
        let t = tmp();
        ProjectFolder::create(&t, "Blink", "", "uno").unwrap();
        // Case-only folder rename, as Finder or Explorer would do it.
        fs::rename(t.join("Blink"), t.join("blink")).unwrap();
        let mut q = ProjectFolder::open(&t.join("blink")).unwrap();
        assert!(q.name_is_stale());
        q.save().unwrap();
        assert_eq!(q.name(), "blink");
        assert!(t.join("blink/blink.pinboard").is_file());
        assert!(!q.name_is_stale());

        // Case-only rename through the API, back to the original case.
        q.rename("Blink").unwrap();
        assert_eq!(q.name(), "Blink");
        assert_eq!(q.file(), t.join("Blink/Blink.pinboard").as_path());
        let r = ProjectFolder::open(&t.join("Blink")).unwrap();
        assert_eq!(r.name(), "Blink");
        assert!(!r.name_is_stale());
    }

    #[cfg(unix)]
    #[test]
    fn failed_folder_rename_restores_file_name() {
        use std::os::unix::fs::PermissionsExt;
        let t = tmp();
        let mut p = ProjectFolder::create(&t, "Old", "", "uno").unwrap();
        // Parent read-only: the .pinboard rename inside the folder still works, the folder
        // rename does not, so the rollback path runs.
        let saved = fs::metadata(&t).unwrap().permissions();
        fs::set_permissions(&t, fs::Permissions::from_mode(0o555)).unwrap();
        // Root ignores the read-only bit (containers, CI): the failure cannot be provoked.
        let probe = t.join("probe");
        if fs::create_dir(&probe).is_ok() {
            let _ = fs::remove_dir(&probe);
            fs::set_permissions(&t, saved).unwrap();
            eprintln!("skipped: read-only directories are not enforced (running as root)");
            return;
        }
        let r = p.rename("New");
        fs::set_permissions(&t, saved).unwrap();
        assert!(r.is_err());
        assert!(t.join("Old/Old.pinboard").is_file());
        assert!(!t.join("Old/New.pinboard").exists());
        assert_eq!(p.name(), "Old");
        assert_eq!(p.file(), t.join("Old/Old.pinboard").as_path());
    }

    #[test]
    fn uppercase_project_extension_counts() {
        let t = tmp();
        ProjectFolder::create(&t, "P", "", "uno").unwrap();
        fs::copy(t.join("P/P.pinboard"), t.join("P/Q.PINBOARD")).unwrap();
        match ProjectFolder::open(&t.join("P")).unwrap_err() {
            ProjectFolderError::MultipleProjectFiles(v) => assert_eq!(v.len(), 2),
            e => panic!("unexpected error: {e}"),
        }
    }

    #[test]
    fn rejects_bad_speed_and_oversized_version() {
        let t = tmp();
        let p = ProjectFolder::create(&t, "V", "", "uno").unwrap();
        for speed in [0.0, 0.001, 10.5, 1e9] {
            edit_meta(p.file(), |v| {
                v["simulation"]["speed"] = serde_json::json!(speed)
            });
            assert!(
                matches!(
                    ProjectFolder::open(p.dir()),
                    Err(ProjectFolderError::BadFile(_))
                ),
                "{speed}"
            );
        }
        edit_meta(p.file(), |v| {
            v["simulation"]["speed"] = serde_json::json!(0.01)
        });
        assert!(ProjectFolder::open(p.dir()).is_ok());
        edit_meta(p.file(), |v| {
            v["format_version"] = serde_json::json!(4_294_967_297u64)
        });
        assert!(matches!(
            ProjectFolder::open(p.dir()),
            Err(ProjectFolderError::NewerFormat { .. })
        ));
    }

    #[test]
    fn recent_list_and_legacy_import() {
        let t = tmp();
        let p = ProjectFolder::create(&t, "R", "", "uno").unwrap();
        let mut list = vec![];
        p.push_recent(&mut list);
        p.push_recent(&mut list);
        assert_eq!(list.len(), 1);
        assert!(list[0].ends_with("R.pinboard"));

        let legacy = t.join("old.json");
        let mut old = {
            let mut d = Project::default();
            d.board = "mega2560".into();
            d
        };
        old.hex_path = "x.hex".into();
        old.save(&legacy).unwrap();
        let n = ProjectFolder::import_legacy(&legacy, &t, "Old", "mega2560").unwrap();
        let (sch, _) = n.load_schematic().unwrap();
        assert_eq!(sch.hex_path, "x.hex");
        assert_eq!(sch.board, "mega2560");
    }
}
