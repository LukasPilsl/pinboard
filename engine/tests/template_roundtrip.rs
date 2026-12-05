//! Saved projects without ground parts stay byte-identical: every starter template project is
//! written, read back and written again. Also prints the bytes' FNV hash so two revisions can be
//! compared (`-- --nocapture`).
use pinboard_core::board::Board;
use pinboard_core::circuit::component_loader::ComponentLibrary;
use pinboard_engine::project::Project;
use pinboard_engine::quickstart::{place_blink_demo, place_pot_demo};

#[test]
fn template_projects_round_trip_byte_identical() {
    let root = env!("CARGO_MANIFEST_DIR");
    let lib = ComponentLibrary::scan(format!("{root}/../components")).unwrap();
    for board_name in ["uno", "mega2560"] {
        let board = Board::load(format!("{root}/../boards/{board_name}/board.toml")).unwrap();
        for (name, place) in [
            (
                "blink",
                place_blink_demo as fn(&mut Project, &ComponentLibrary) -> Result<(), String>,
            ),
            ("pot", place_pot_demo),
        ] {
            let mut p = Project::default_for(board_name, &board);
            place(&mut p, &lib).unwrap();
            let saved = serde_json::to_string_pretty(&p).unwrap();
            assert!(!saved.contains("\"ground\""), "{name}: no ground key");
            assert!(saved.contains("\"origin\""), "{name}: origin kept");
            let back: Project = serde_json::from_str(&saved).unwrap();
            assert_eq!(
                serde_json::to_string_pretty(&back).unwrap(),
                saved,
                "{name} {board_name}"
            );
            let mut h = 0xcbf29ce484222325u64;
            for b in saved.bytes() {
                h ^= u64::from(b);
                h = h.wrapping_mul(0x100000001b3);
            }
            println!("TEMPLATE {name} {board_name} {h:016x}");
        }
    }
}
