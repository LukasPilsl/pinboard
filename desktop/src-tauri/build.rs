//! Builds the `pinboard-discovery` tool and stages it as a Tauri sidecar
//! (`binaries/pinboard-discovery-<target triple>`, bundled via `bundle.externalBin`), so the
//! installed app always ships the binary that "Install Arduino IDE connection" copies.
//! A nested cargo with its own target dir avoids a lock on the outer build.
use std::path::PathBuf;
use std::process::Command;

fn main() {
    gen_component_list();
    stage_discovery();
    tauri_build::build()
}

fn stage_discovery() {
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let root = manifest.join("../..");
    let target = std::env::var("TARGET").unwrap();
    println!("cargo:rustc-env=PINBOARD_TARGET={target}");
    let release = std::env::var("PROFILE")
        .map(|p| p == "release")
        .unwrap_or(false);
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("discovery-target");
    for p in [
        "discovery/src",
        "discovery/platform",
        "discovery/Cargo.toml",
    ] {
        println!("cargo:rerun-if-changed={}", root.join(p).display());
    }
    let mut cmd = Command::new(std::env::var("CARGO").unwrap_or_else(|_| "cargo".into()));
    cmd.current_dir(&root)
        .args(["build", "-p", "pinboard-discovery", "--target", &target])
        .arg("--target-dir")
        .arg(&out);
    if release {
        cmd.arg("--release");
    }
    // The outer build's flags must not leak into the nested invocation.
    for k in [
        "RUSTFLAGS",
        "CARGO_ENCODED_RUSTFLAGS",
        "RUSTC_WRAPPER",
        "CARGO_BUILD_TARGET",
    ] {
        cmd.env_remove(k);
    }
    let st = cmd.status().expect("run cargo for pinboard-discovery");
    assert!(st.success(), "building pinboard-discovery failed");
    let exe = if target.contains("windows") {
        ".exe"
    } else {
        ""
    };
    for bin in ["pinboard-discovery", "pinboard-monitor"] {
        let built = out
            .join(&target)
            .join(if release { "release" } else { "debug" })
            .join(format!("{bin}{exe}"));
        let dst_dir = manifest.join("binaries");
        std::fs::create_dir_all(&dst_dir).expect("create binaries dir");
        let dst = dst_dir.join(format!("{bin}-{target}{exe}"));
        // Only rewrite when changed so tauri-build does not retrigger needlessly.
        let new = std::fs::read(&built).expect("read built binary");
        if std::fs::read(&dst).map(|o| o != new).unwrap_or(true) {
            std::fs::write(&dst, new).expect("stage sidecar");
        }
        // Always executable, also when the contents were unchanged: Tauri copies this file over
        // target/<profile>/pinboard-discovery, and a plain write would leave it 0644.
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&dst, std::fs::Permissions::from_mode(0o755))
                .expect("chmod sidecar");
        }
    }
}

/// Writes `$OUT_DIR/components_gen.rs` with `COMPONENT_TOMLS`, one `include_str!` per
/// `components/*/component.toml`, so adding a component folder needs no Rust edit.
fn gen_component_list() {
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let dir = manifest.join("../../components");
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
        .expect("read components dir")
        .filter_map(|e| e.ok())
        .map(|e| e.path().join("component.toml"))
        .filter(|p| p.is_file())
        .collect();
    files.sort();
    let mut src = String::from("pub const COMPONENT_TOMLS: &[&str] = &[\n");
    for f in files {
        let f = f.canonicalize().expect("canonical component path");
        println!("cargo:rerun-if-changed={}", f.display());
        src.push_str(&format!("    include_str!({:?}),\n", f.to_str().unwrap()));
    }
    src.push_str("];\n");
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("components_gen.rs");
    std::fs::write(out, src).expect("write components_gen.rs");
}
