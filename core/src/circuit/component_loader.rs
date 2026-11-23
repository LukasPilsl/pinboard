//! Scans a `components/` directory for `<name>/component.toml` files.

use super::component::Component;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Debug)]
pub struct LoadError {
    pub path: PathBuf,
    pub message: String,
}

impl std::fmt::Display for LoadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.path.display(), self.message)
    }
}

impl std::error::Error for LoadError {}

#[derive(Debug, Default, Clone)]
pub struct ComponentLibrary {
    components: BTreeMap<String, Component>,
}

impl ComponentLibrary {
    /// Loads every component; fails with all errors if any component is bad.
    pub fn scan(dir: impl AsRef<Path>) -> Result<ComponentLibrary, Vec<LoadError>> {
        let (lib, errors) = Self::scan_lenient(dir);
        if errors.is_empty() {
            Ok(lib)
        } else {
            Err(errors)
        }
    }

    /// Loads all valid components and reports the errors of the rest.
    pub fn scan_lenient(dir: impl AsRef<Path>) -> (ComponentLibrary, Vec<LoadError>) {
        let dir = dir.as_ref();
        let mut lib = ComponentLibrary::default();
        let mut errors = Vec::new();
        let rd = match std::fs::read_dir(dir) {
            Ok(r) => r,
            Err(e) => {
                errors.push(LoadError {
                    path: dir.to_path_buf(),
                    message: format!("cannot read directory: {e}"),
                });
                return (lib, errors);
            }
        };
        let mut folders: Vec<PathBuf> = rd
            .filter_map(|r| r.ok().map(|d| d.path()))
            .filter(|p| p.is_dir())
            .collect();
        folders.sort();
        let mut origin: BTreeMap<String, PathBuf> = BTreeMap::new();
        for folder in folders {
            let file = folder.join("component.toml");
            if !file.is_file() {
                continue;
            }
            let err = |message: String| LoadError {
                path: file.clone(),
                message,
            };
            let text = match std::fs::read_to_string(&file) {
                Ok(t) => t,
                Err(e) => {
                    errors.push(err(format!("io error: {e}")));
                    continue;
                }
            };
            let comp = match Component::from_toml_str(&text) {
                Ok(c) => c,
                Err(m) => {
                    errors.push(err(m));
                    continue;
                }
            };
            let folder_name = folder
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            if folder_name != comp.name() {
                errors.push(err(format!(
                    "folder name '{folder_name}' must equal component.name '{}'",
                    comp.name()
                )));
                continue;
            }
            if let Some(svg) = &comp.footprint.svg {
                if svg_escapes_folder(&folder, svg) {
                    errors.push(err("svg path must stay inside the component folder".into()));
                    continue;
                }
                if !folder.join(svg).is_file() {
                    errors.push(err(format!("svg file '{svg}' not found")));
                    continue;
                }
            }
            let name = comp.name().to_string();
            if let Some(first) = origin.get(&name) {
                errors.push(err(format!(
                    "duplicate component name '{name}' (also in {})",
                    first.display()
                )));
                continue;
            }
            origin.insert(name.clone(), file.clone());
            lib.components.insert(name, comp);
        }
        (lib, errors)
    }

    /// Adds or replaces a component (for instance variants built by an application).
    pub fn insert(&mut self, c: Component) -> Option<Component> {
        self.components.insert(c.name().to_string(), c)
    }

    pub fn get(&self, name: &str) -> Option<&Component> {
        self.components.get(name)
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.components.keys().map(String::as_str)
    }

    pub fn len(&self) -> usize {
        self.components.len()
    }

    pub fn is_empty(&self) -> bool {
        self.components.is_empty()
    }
}

/// True if `svg` is absolute, contains `..`/root/prefix components, or
/// resolves (through symlinks) to a location outside `folder`. A missing file
/// is not an escape; the caller reports it separately.
fn svg_escapes_folder(folder: &Path, svg: &str) -> bool {
    let rel = Path::new(svg);
    let lexically_bad = rel.is_absolute()
        || rel.components().any(|c| {
            matches!(
                c,
                std::path::Component::ParentDir
                    | std::path::Component::RootDir
                    | std::path::Component::Prefix(_)
            )
        });
    if lexically_bad {
        return true;
    }
    match (folder.join(svg).canonicalize(), folder.canonicalize()) {
        (Ok(target), Ok(base)) => !target.starts_with(base),
        _ => false,
    }
}
