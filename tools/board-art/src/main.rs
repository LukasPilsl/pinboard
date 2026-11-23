//! `cargo run -p board-art -- <uno|mega2560> [input] [--out art.json] [--svg out.svg]`
//!
//! `input` is a directory that contains the Eagle `.brd` (searched recursively), or a `.zip`
//! (extracted with the system `unzip`). Default: `reference/arduino/<board>/cad-files`.
use board_art::{generate, to_svg};
use std::path::{Path, PathBuf};
use std::process::Command;

fn find_brd(dir: &Path) -> Option<PathBuf> {
    let mut found: Vec<PathBuf> = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).ok()?.flatten() {
            let p = e.path();
            if p.is_dir() {
                if p.file_name().is_some_and(|n| n != "__MACOSX") {
                    stack.push(p);
                }
            } else if p.extension().is_some_and(|x| x == "brd") {
                found.push(p);
            }
        }
    }
    found.sort();
    found.into_iter().next()
}

fn run() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let board = args
        .next()
        .ok_or("usage: board-art <uno|mega2560> [input] [--out F] [--svg F]")?;
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut input: Option<PathBuf> = None;
    let mut out = root.join(format!("boards/{board}/art.json"));
    let mut svg: Option<PathBuf> = None;
    while let Some(a) = args.next() {
        match a.as_str() {
            "--out" => out = args.next().ok_or("--out needs a path")?.into(),
            "--svg" => svg = Some(args.next().ok_or("--svg needs a path")?.into()),
            _ => input = Some(a.into()),
        }
    }
    let input = input.unwrap_or_else(|| root.join(format!("reference/arduino/{board}/cad-files")));
    let mut tmp: Option<PathBuf> = None;
    let dir = if input.extension().is_some_and(|x| x == "zip") {
        let t = std::env::temp_dir().join(format!("board-art-{}-{board}", std::process::id()));
        std::fs::create_dir_all(&t).map_err(|e| e.to_string())?;
        let ok = Command::new("unzip")
            .args(["-o", "-q"])
            .arg(&input)
            .arg("-d")
            .arg(&t)
            .status()
            .map_err(|e| format!("cannot run unzip: {e}"))?
            .success();
        if !ok {
            return Err("unzip failed".into());
        }
        tmp = Some(t.clone());
        t
    } else {
        input
    };
    let brd = find_brd(&dir).ok_or_else(|| format!("no .brd under {}", dir.display()))?;
    let text = std::fs::read_to_string(&brd).map_err(|e| format!("{}: {e}", brd.display()))?;
    let art = generate(&text, &board)?;
    if let Some(t) = tmp {
        let _ = std::fs::remove_dir_all(t);
    }
    art.validate().map_err(|e| e.to_string())?;
    let json = art.to_json_string();
    if let Some(p) = out.parent() {
        std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
    }
    std::fs::write(&out, &json).map_err(|e| e.to_string())?;
    println!("wrote {} ({} bytes)", out.display(), json.len());
    if let Some(s) = svg {
        if let Some(p) = s.parent() {
            std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
        }
        std::fs::write(&s, to_svg(&art)).map_err(|e| e.to_string())?;
        println!("wrote {}", s.display());
    }
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("board-art: {e}");
        std::process::exit(1);
    }
}
