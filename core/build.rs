//! Registers every part model: each `src/circuit/parts/<type>.rs` becomes a module and an entry
//! of `PARTS`. Files starting with `_` or named `mod.rs` are skipped; files starting with
//! `test_` are compiled for unit tests only.
use std::path::PathBuf;

fn main() {
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let dir = manifest.join("src/circuit/parts");
    println!("cargo:rerun-if-changed={}", dir.display());
    println!("cargo:rerun-if-changed=build.rs");
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .expect("read src/circuit/parts")
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "rs"))
        .filter_map(|p| p.file_stem().map(|s| s.to_string_lossy().into_owned()))
        .filter(|n| n != "mod" && !n.starts_with('_'))
        .collect();
    names.sort();
    let mut mods = String::new();
    let mut list = String::new();
    for n in &names {
        assert!(
            n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'),
            "part file name '{n}' must be a valid module name"
        );
        let cfg = if n.starts_with("test_") {
            "#[cfg(test)]\n"
        } else {
            ""
        };
        let path = dir.join(format!("{n}.rs"));
        mods.push_str(&format!(
            "{cfg}#[path = {:?}]\npub mod {n};\n",
            path.to_str().unwrap()
        ));
        list.push_str(&format!("    {cfg}&{n}::PART,\n"));
    }
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("parts_gen.rs");
    std::fs::write(
        out,
        format!("{mods}\n/// Every registered part type.\npub static PARTS: &[&crate::circuit::part::PartType] = &[\n{list}];\n"),
    )
    .unwrap();
}
