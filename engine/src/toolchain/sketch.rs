//! Sketch folders: naming, listing, reading, atomic writing, examples.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub const NEW_SKETCH_TEMPLATE: &str = "void setup() {\n}\n\nvoid loop() {\n}\n";
const MAX_NAME: usize = 63;
const MAX_SKETCH_BYTES: u64 = 2 * 1024 * 1024;

#[derive(Debug)]
pub enum SketchError {
    InvalidName(String),
    Exists(PathBuf),
    NotInside(PathBuf),
    Io(io::Error),
}

impl std::fmt::Display for SketchError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SketchError::InvalidName(n) => write!(
                f,
                "invalid sketch name {n:?}: use letters, digits, '_' and '-' (max {MAX_NAME})"
            ),
            SketchError::Exists(p) => write!(f, "{} already exists", p.display()),
            SketchError::NotInside(p) => write!(f, "{} is outside the allowed folder", p.display()),
            SketchError::Io(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for SketchError {}

impl From<io::Error> for SketchError {
    fn from(e: io::Error) -> Self {
        SketchError::Io(e)
    }
}

/// Default sketchbook: `~/Documents/Arduino` (macOS, Windows), `~/Arduino` (Linux).
pub fn sketchbook_dir() -> Option<PathBuf> {
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"))?;
    Some(sketchbook_dir_for(Path::new(&home)))
}

pub fn sketchbook_dir_for(home: &Path) -> PathBuf {
    if cfg!(any(target_os = "macos", windows)) {
        home.join("Documents").join("Arduino")
    } else {
        home.join("Arduino")
    }
}

/// Accept only `[A-Za-z0-9_-]`, 1..=63 chars, not starting with `-`.
pub fn sanitize_name(name: &str) -> Result<String, SketchError> {
    let ok = !name.is_empty()
        && name.len() <= MAX_NAME
        && !name.starts_with('-')
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
    if ok && !is_reserved(name) {
        Ok(name.to_string())
    } else {
        Err(SketchError::InvalidName(name.to_string()))
    }
}

/// Windows reserved device names (any case, optionally with `.` or extension).
fn is_reserved(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or(name).to_ascii_uppercase();
    matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || ((stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.len() == 4
            && matches!(stem.as_bytes()[3], b'1'..=b'9'))
}

/// `<root>/<name>/<name>.ino` after validating `name`.
pub fn sketch_file(root: &Path, name: &str) -> Result<PathBuf, SketchError> {
    let n = sanitize_name(name)?;
    Ok(root.join(&n).join(format!("{n}.ino")))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SketchInfo {
    pub name: String,
    pub ino_path: PathBuf,
}

/// Folders directly under `root` that contain `<folder>/<folder>.ino`, sorted.
pub fn list_sketches(root: &Path) -> Vec<SketchInfo> {
    let mut out = Vec::new();
    let Ok(rd) = fs::read_dir(root) else {
        return out;
    };
    for e in rd.flatten() {
        let Some(name) = e.file_name().to_str().map(str::to_string) else {
            continue;
        };
        let ino = e.path().join(format!("{name}.ino"));
        if e.path().is_dir() && ino.is_file() {
            out.push(SketchInfo {
                name,
                ino_path: ino,
            });
        }
    }
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    out
}

/// Create a new sketch from `text` (default template); fails if it exists.
pub fn create_sketch(root: &Path, name: &str, text: Option<&str>) -> Result<PathBuf, SketchError> {
    let path = sketch_file(root, name)?;
    if path.exists() {
        return Err(SketchError::Exists(path));
    }
    write_atomic(&path, text.unwrap_or(NEW_SKETCH_TEMPLATE))?;
    Ok(path)
}

pub fn save_sketch(root: &Path, name: &str, text: &str) -> Result<PathBuf, SketchError> {
    let path = sketch_file(root, name)?;
    write_atomic(&path, text)?;
    Ok(path)
}

pub fn read_sketch(root: &Path, name: &str) -> Result<String, SketchError> {
    Ok(read_text(&sketch_file(root, name)?)?)
}

/// Read a text file, refusing files over 2 MB.
pub fn read_text(path: &Path) -> io::Result<String> {
    if fs::metadata(path)?.len() > MAX_SKETCH_BYTES {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "file too large"));
    }
    let bytes = fs::read(path)?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// Write via a temp file in the same folder, then rename over the target.
pub fn write_atomic(path: &Path, text: &str) -> io::Result<()> {
    let dir = path
        .parent()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "no parent"))?;
    fs::create_dir_all(dir)?;
    let file = path
        .file_name()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "no file name"))?
        .to_string_lossy();
    let mut f_and_tmp = None;
    for i in 0..16u32 {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.subsec_nanos())
            .unwrap_or(0);
        let tmp = dir.join(format!(".{file}.{}.{i}.{nanos:x}.tmp", std::process::id()));
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp)
        {
            Ok(f) => {
                f_and_tmp = Some((f, tmp));
                break;
            }
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
    }
    let (mut f, tmp) = f_and_tmp
        .ok_or_else(|| io::Error::new(io::ErrorKind::AlreadyExists, "no free temp name"))?;
    if let Err(e) = io::Write::write_all(&mut f, text.as_bytes()) {
        let _ = fs::remove_file(&tmp);
        return Err(e);
    }
    drop(f);
    fs::rename(&tmp, path).inspect_err(|_| {
        let _ = fs::remove_file(&tmp);
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Example {
    pub category: String,
    pub name: String,
    pub ino_path: PathBuf,
}

/// Pinboard's own examples: `<firmware_dir>/<name>/<name>.ino`.
pub fn pinboard_examples(firmware_dir: &Path) -> Vec<Example> {
    list_sketches(firmware_dir)
        .into_iter()
        .map(|s| Example {
            category: "Pinboard examples".into(),
            name: s.name,
            ino_path: s.ino_path,
        })
        .collect()
}

/// Built-in IDE examples next to the CLI: `<cli dir>/Examples/<Category>/<Name>/<Name>.ino`.
/// Read-only listing; `None`-equivalent is an empty list.
pub fn builtin_examples(cli: &Path) -> Vec<Example> {
    let Some(dir) = cli.parent().map(|p| p.join("Examples")) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let Ok(cats) = fs::read_dir(&dir) else {
        return out;
    };
    for c in cats.flatten() {
        let category = c.file_name().to_string_lossy().into_owned();
        for s in list_sketches(&c.path()) {
            out.push(Example {
                category: category.clone(),
                name: s.name,
                ino_path: s.ino_path,
            });
        }
    }
    out.sort_by(|a, b| (&a.category, &a.name).cmp(&(&b.category, &b.name)));
    out
}
