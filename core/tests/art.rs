//! Board art assets (`boards/*/art.json`) must load and line up with the logical board.
use pinboard_core::art::{BoardArt, ColorRole, LayerKind, PartKind, Shape};
use pinboard_core::board::{Board, Header};

fn path(board: &str, file: &str) -> String {
    format!("{}/../boards/{board}/{file}", env!("CARGO_MANIFEST_DIR"))
}

const BOARDS: [&str; 2] = ["uno", "mega2560"];

fn both(board: &str) -> (Board, BoardArt) {
    (
        Board::load(path(board, "board.toml")).unwrap(),
        BoardArt::load(path(board, "art.json")).unwrap(),
    )
}

#[test]
fn art_loads_and_is_canonical() {
    for b in BOARDS {
        let text = std::fs::read_to_string(path(b, "art.json")).unwrap();
        let art = BoardArt::from_json_str(&text).unwrap();
        // The committed file is exactly the generator's canonical serialization.
        assert_eq!(art.to_json_string(), text, "{b} art.json is not canonical");
        assert!(
            art.source.contains("CC BY-SA 4.0"),
            "{b} must carry its license"
        );
    }
}

#[test]
fn art_size_matches_layout_and_file_is_small() {
    for b in BOARDS {
        let (board, art) = both(b);
        let l = board.layout.as_ref().unwrap();
        assert!((art.width_mm - l.width_mm).abs() < 0.1, "{b} width");
        assert!((art.height_mm - l.height_mm).abs() < 0.1, "{b} height");
        let len = std::fs::metadata(path(b, "art.json")).unwrap().len();
        assert!(len < 600 * 1024, "{b} art.json is {len} bytes");
    }
}

#[test]
fn art_has_expected_parts() {
    for b in BOARDS {
        let (_, art) = both(b);
        let has = |k: PartKind| art.components.iter().any(|c| c.kind == k);
        for k in [
            PartKind::Mcu,
            PartKind::UsbConnector,
            PartKind::DcJack,
            PartKind::ResetButton,
            PartKind::Crystal,
            PartKind::Led,
            PartKind::Header,
        ] {
            assert!(has(k), "{b} has no {k:?}");
        }
        assert!(
            art.labels
                .iter()
                .any(|l| l.text.contains("2560") || l.text == "UNO R3"),
            "{b} model label"
        );
        assert!(art.layers.iter().any(|l| l.kind == LayerKind::BoardFill));
    }
}

#[test]
fn bounding_boxes_are_on_the_board() {
    // The USB-B and DC jack legitimately overhang the board edge by a few mm.
    const OVERHANG: f64 = 8.0;
    for b in BOARDS {
        let (_, art) = both(b);
        for c in &art.components {
            let bb = c.bbox;
            assert!(
                bb[0] >= -OVERHANG
                    && bb[1] >= -OVERHANG
                    && bb[2] <= art.width_mm + OVERHANG
                    && bb[3] <= art.height_mm + OVERHANG,
                "{b} part {} bbox {bb:?} off board",
                c.name
            );
            for s in &c.shapes {
                let sb = s.bounds();
                assert!(
                    sb[0] >= bb[0] - 1e-6 && sb[2] <= bb[2] + 1e-6,
                    "{b} {} shape outside its bbox",
                    c.name
                );
            }
        }
        for s in art.all_shapes() {
            let sb = s.bounds();
            assert!(
                sb[0] > -OVERHANG && sb[2] < art.width_mm + OVERHANG,
                "{b} {s:?}"
            );
            assert!(
                sb[1] > -OVERHANG && sb[3] < art.height_mm + OVERHANG,
                "{b} {s:?}"
            );
        }
    }
}

/// Placement rule from docs/board-format.md (Header pins), Eagle coordinates (Y up).
fn place(h: &Header, i: usize) -> (f64, f64) {
    if h.rows == Some(1) {
        let n = h.cols.unwrap() as f64;
        (h.x_mm + (i as f64 - (n - 1.0) / 2.0) * 2.54, h.y_mm)
    } else {
        let x = h.x_mm + if i.is_multiple_of(2) { -1.27 } else { 1.27 };
        (x, h.y_mm + 21.59 - 2.54 * (i / 2) as f64)
    }
}

#[test]
fn header_pads_line_up_with_logical_pins() {
    for b in BOARDS {
        let (board, art) = both(b);
        let pads: Vec<(f64, f64)> = art
            .layers
            .iter()
            .filter(|l| l.kind == LayerKind::Copper)
            .flat_map(|l| l.shapes.iter())
            .filter_map(|s| match s {
                Shape::Circle {
                    x,
                    y,
                    color: ColorRole::PadGold,
                    ..
                } => Some((*x, *y)),
                _ => None,
            })
            .collect();
        let mut checked = 0;
        for h in &board.layout.as_ref().unwrap().headers {
            for i in 0..h.pins.len() {
                let (ex, ey) = place(h, i);
                let (sx, sy) = (ex, art.height_mm - ey);
                assert!(
                    pads.iter()
                        .any(|p| (p.0 - sx).abs() < 0.05 && (p.1 - sy).abs() < 0.05),
                    "{b} header {} pin {} ({}) has no art pad near ({sx:.3}, {sy:.3})",
                    h.name,
                    i,
                    h.pins[i]
                );
                checked += 1;
            }
        }
        assert!(checked >= 20, "{b}: only {checked} pads compared");
    }
}

#[test]
fn rejects_broken_art() {
    let mut art = both("uno").1;
    art.width_mm = 0.0;
    assert!(art.validate().is_err());
    assert!(BoardArt::from_json_str("{}").is_err());
}
