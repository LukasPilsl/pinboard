//! Decision D1 (docs/legal-audit.md B4): the committed board art carries no Arduino brand text.
//! Needs no reference files: it reads `boards/*/art.json` only.
use pinboard_core::art::BoardArt;
use std::path::Path;

/// `arduino`, `www.`, `ITALY` and `MADE IN` anywhere (case-insensitive), and `TM` as a whole word.
fn branded(text: &str) -> bool {
    let low = text.to_lowercase();
    low.contains("arduino")
        || low.contains("www.")
        || low.contains("italy")
        || low.contains("made in")
        || low.split(|c: char| !c.is_alphanumeric()).any(|w| w == "tm")
}

fn load(board: &str) -> BoardArt {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../boards/{board}/art.json"));
    BoardArt::load(p).unwrap()
}

#[test]
fn board_art_has_no_brand_text_and_expected_label_count() {
    // (board, art name, label count): golden values after the brand filter.
    for (board, name, count) in [("uno", "UNO R3", 47), ("mega2560", "MEGA 2560 R3", 99)] {
        let art = load(board);
        assert_eq!(art.name, name);
        assert!(!branded(&art.name), "{board}: name {:?}", art.name);
        assert_eq!(art.labels.len(), count, "{board}: label count");
        for l in &art.labels {
            assert!(!branded(&l.text), "{board}: brand label {:?}", l.text);
        }
    }
}

#[test]
fn matcher_catches_the_known_strings() {
    for s in [
        "Arduino",
        "ARDUINO UNO",
        "Arduino.org",
        "www.arduino.cc",
        "TM",
        "tm",
        "ITALY",
        "MADE IN",
    ] {
        assert!(branded(s), "{s}");
    }
    for s in ["UNO R3", "MEGA 2560", "ICSP", "ATMEGA", "TX"] {
        assert!(!branded(s), "{s}");
    }
}
