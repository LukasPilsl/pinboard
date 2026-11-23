//! Needs the gitignored Eagle files: `reference/arduino/<board>/cad-files/**/*.brd` in the repo
//! root, or the directory in env `PINBOARD_REFERENCE` (the `reference` folder). Skips when absent.
use std::path::{Path, PathBuf};

fn find(dir: &Path) -> Option<PathBuf> {
    for e in std::fs::read_dir(dir).ok()?.flatten() {
        let p = e.path();
        if p.is_dir() {
            if p.file_name().is_some_and(|n| n != "__MACOSX") {
                if let Some(f) = find(&p) {
                    return Some(f);
                }
            }
        } else if p.extension().is_some_and(|x| x == "brd") {
            return Some(p);
        }
    }
    None
}

fn brd(board: &str) -> Option<String> {
    let root = std::env::var("PINBOARD_REFERENCE")
        .map(PathBuf::from)
        .unwrap_or_else(|_| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../reference"));
    let f = find(&root.join(format!("arduino/{board}/cad-files")))?;
    std::fs::read_to_string(f).ok()
}

#[test]
fn generator_is_deterministic_and_matches_committed_art() {
    for b in ["uno", "mega2560"] {
        let Some(text) = brd(b) else {
            eprintln!("skip {b}: reference Eagle files not found");
            continue;
        };
        let a = board_art::generate(&text, b).unwrap().to_json_string();
        let c = board_art::generate(&text, b).unwrap().to_json_string();
        assert_eq!(a, c, "{b}: two runs differ");
        let committed = std::fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../boards/{b}/art.json")),
        )
        .unwrap();
        assert_eq!(
            a, committed,
            "{b}: boards/{b}/art.json is stale, rerun board-art"
        );
        let svg = board_art::to_svg(&board_art::generate(&text, b).unwrap());
        assert_eq!(
            svg,
            board_art::to_svg(&board_art::generate(&text, b).unwrap())
        );
    }
}
