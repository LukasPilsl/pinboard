use pinboard_core::board::{Board, BoardError};
use std::collections::HashMap;

fn root(p: &str) -> String {
    format!("{}/../boards/{p}/board.toml", env!("CARGO_MANIFEST_DIR"))
}

/// `D<n>` or `A<n>` with digits only (`AREF` is not a pin name).
fn is_pin_name(n: &str) -> bool {
    (n.starts_with('D') || n.starts_with('A'))
        && n.len() > 1
        && n[1..].chars().all(|c| c.is_ascii_digit())
}

/// All header pin names of a board, with the header they sit in.
fn listed(b: &Board) -> Vec<(String, String)> {
    b.layout
        .as_ref()
        .map(|l| {
            l.headers
                .iter()
                .flat_map(|h| h.pins.iter().map(move |n| (h.name.clone(), n.clone())))
                .collect()
        })
        .unwrap_or_default()
}

fn count(b: &Board, name: &str) -> usize {
    listed(b).iter().filter(|(_, n)| n == name).count()
}

fn check_board_headers(b: &Board) {
    let mut owners: HashMap<&str, Vec<String>> = HashMap::new();
    let all = listed(b);
    for (h, n) in &all {
        owners.entry(n.as_str()).or_default().push(h.clone());
    }
    for p in &b.pins {
        let at = owners.get(p.name.as_str()).map(|v| v.len()).unwrap_or(0);
        assert_eq!(
            at, 1,
            "{} must be in exactly one header, found {at}",
            p.name
        );
    }
    for (n, hs) in &owners {
        if is_pin_name(n) {
            assert!(b.pins.iter().any(|p| p.name == *n), "unknown {n}");
            assert_eq!(hs.len(), 1, "{n} in several headers: {hs:?}");
        }
    }
    for h in &b.layout.as_ref().unwrap().headers {
        if h.pins.is_empty() {
            continue;
        }
        let want = (h.rows.unwrap() * h.cols.unwrap()) as usize;
        assert_eq!(h.pins.len(), want, "header {} pin count", h.name);
        // Pin names (D/A) are unique per header; power signals such as GND may repeat.
        let mut seen = std::collections::HashSet::new();
        for n in h.pins.iter().filter(|n| is_pin_name(n)) {
            assert!(seen.insert(n), "duplicate {n} in header {}", h.name);
        }
    }
}

#[test]
fn uno_headers_cover_every_pin_once() {
    let u = Board::load(root("uno")).unwrap();
    check_board_headers(&u);
    assert_eq!(count(&u, "GND"), 3, "Uno GND: POWER x2 + IOH x1");
    assert_eq!(count(&u, "5V"), 1);
    assert_eq!(count(&u, "3V3"), 1);
    assert_eq!(count(&u, "VIN"), 1);
    assert_eq!(count(&u, "IOREF"), 1);
    assert_eq!(count(&u, "RESET"), 1);
    assert_eq!(count(&u, "NC"), 1);
}

#[test]
fn uno_header_pin_counts() {
    let u = Board::load(root("uno")).unwrap();
    let hs = &u.layout.as_ref().unwrap().headers;
    let counts: Vec<(&str, usize)> = hs.iter().map(|h| (h.name.as_str(), h.pins.len())).collect();
    assert_eq!(
        counts,
        vec![
            ("POWER", 8),
            ("AD", 6),
            ("IOH", 10),
            ("IOL", 8),
            ("ICSP", 0)
        ]
    );
}

#[test]
fn mega_headers_cover_every_pin_once() {
    let m = Board::load(root("mega2560")).unwrap();
    check_board_headers(&m);
    // POWER x2 + JP6 x1 + XIO x2 listed. ICSP (one more GND) is not listed, see the board file.
    assert_eq!(count(&m, "GND"), 5);
    assert_eq!(count(&m, "5V"), 3);
    let hs = &m.layout.as_ref().unwrap().headers;
    let counts: Vec<(&str, usize)> = hs.iter().map(|h| (h.name.as_str(), h.pins.len())).collect();
    assert_eq!(
        counts,
        vec![
            ("POWER", 8),
            ("ADCL", 8),
            ("ADCH", 8),
            ("JP6", 10),
            ("PWML", 8),
            ("COMMUNICATION", 8),
            ("XIO", 36),
            ("ICSP", 0),
        ]
    );
}

const BASE_PINS: &str = "[[pins]]\nname='D0'\ndigital=0\nport='D'\nbit=0\n[[pins]]\nname='D1'\ndigital=1\nport='D'\nbit=1\n";

/// Two-pin board (D0, D1) with the given `[[layout.headers]]` text.
fn with_headers(headers: &str) -> String {
    format!(
        "name='x'\nmcu='m'\ndigital_pins=2\nanalog_pins=0\n[layout]\nwidth_mm=10.0\nheight_mm=10.0\n{headers}{BASE_PINS}"
    )
}

fn header(name: &str, rows: u32, cols: u32, pins: &str) -> String {
    format!(
        "[[layout.headers]]\nname='{name}'\nx_mm=1.0\ny_mm=1.0\nrows={rows}\ncols={cols}\npins=[{pins}]\n"
    )
}

fn invalid_msgs(s: &str) -> Vec<String> {
    match Board::from_toml_str(s) {
        Err(BoardError::Invalid(e)) => e,
        other => panic!("expected Invalid, got {other:?}"),
    }
}

#[test]
fn accepts_good_headers() {
    let s = with_headers(&header("H", 1, 2, "'D0','D1'"));
    Board::from_toml_str(&s).unwrap();
}

#[test]
fn rejects_pin_count_mismatch() {
    let s = with_headers(&(header("H", 1, 2, "'D0'") + &header("I", 1, 1, "'D1'")));
    let e = invalid_msgs(&s);
    assert!(
        e.iter()
            .any(|m| m.contains("lists 1 pins but rows x cols = 2")),
        "{e:?}"
    );
}

#[test]
fn rejects_duplicate_name_in_header() {
    let s = with_headers(&header("H", 1, 2, "'D0','D0'"));
    let e = invalid_msgs(&s);
    assert!(
        e.iter()
            .any(|m| m.contains("duplicate pin name D0 in header H")),
        "{e:?}"
    );
}

#[test]
fn rejects_unknown_pin_name() {
    let s = with_headers(&header("H", 1, 2, "'D0','D9'"));
    let e = invalid_msgs(&s);
    assert!(e.iter().any(|m| m.contains("unknown pin name D9")), "{e:?}");
}

#[test]
fn rejects_pin_listed_in_two_headers() {
    let s = with_headers(&(header("H", 1, 2, "'D0','D1'") + &header("I", 1, 1, "'D1'")));
    let e = invalid_msgs(&s);
    assert!(
        e.iter()
            .any(|m| m.contains("pin D1 appears in headers H and I")),
        "{e:?}"
    );
}

#[test]
fn rejects_pin_missing_from_headers() {
    let s = with_headers(&header("H", 1, 1, "'D0'"));
    let e = invalid_msgs(&s);
    assert!(
        e.iter()
            .any(|m| m.contains("pin D1 is not listed in any header")),
        "{e:?}"
    );
}

#[test]
fn rejects_disallowed_header_name() {
    let s = with_headers(&header("H", 1, 2, "'D0','FOO'"));
    let e = invalid_msgs(&s);
    assert!(
        e.iter()
            .any(|m| m.contains("pin name FOO is not an allowed name")),
        "{e:?}"
    );
}

#[test]
fn allowed_power_names_are_accepted() {
    let s = with_headers(
        &(header("P", 1, 4, "'5V','3V3','GND','VIN'")
            + &header("Q", 1, 2, "'D0','D1'")
            + &header("R", 1, 1, "'AREF'")),
    );
    Board::from_toml_str(&s).unwrap();
}

#[test]
fn huge_rows_return_error_without_overflow() {
    let s = with_headers(&header("H", u32::MAX, 2, "'D0','D1'"));
    let e = invalid_msgs(&s);
    assert!(!e.is_empty(), "{e:?}");
}

/// Pinned positions in header order (docs/board-format.md, Header pins).
fn header_pins(b: &Board, header: &str) -> Vec<String> {
    b.layout
        .as_ref()
        .unwrap()
        .headers
        .iter()
        .find(|h| h.name == header)
        .unwrap_or_else(|| panic!("no header {header}"))
        .pins
        .clone()
}

#[test]
fn header_order_is_pinned_per_board() {
    let u = Board::load(root("uno")).unwrap();
    let power = header_pins(&u, "POWER");
    assert_eq!(
        &power[0..8],
        ["NC", "IOREF", "RESET", "3V3", "5V", "GND", "GND", "VIN"]
    );
    let iol = header_pins(&u, "IOL");
    assert_eq!(iol.first().map(String::as_str), Some("D7"));
    assert_eq!(iol.last().map(String::as_str), Some("D0"));
    let ioh = header_pins(&u, "IOH");
    assert_eq!(ioh.first().map(String::as_str), Some("SCL"));
    assert_eq!(ioh.last().map(String::as_str), Some("D8"));

    let m = Board::load(root("mega2560")).unwrap();
    let pwml = header_pins(&m, "PWML");
    assert_eq!(pwml.first().map(String::as_str), Some("D7"));
    assert_eq!(pwml.last().map(String::as_str), Some("D0"));
    let comm = header_pins(&m, "COMMUNICATION");
    assert_eq!(comm.first().map(String::as_str), Some("D14"));
    assert_eq!(comm.last().map(String::as_str), Some("D21"));
    let xio = header_pins(&m, "XIO");
    assert_eq!(&xio[0..2], ["5V", "5V"]);
}

/// Placement rule from docs/board-format.md (Header pins). Returns (x, y) in Eagle mm.
fn place(h: &pinboard_core::board::Header, i: usize) -> (f64, f64) {
    if h.rows == Some(1) {
        let n = h.cols.unwrap() as f64;
        (h.x_mm + (i as f64 - (n - 1.0) / 2.0) * 2.54, h.y_mm)
    } else {
        let x = h.x_mm + if i.is_multiple_of(2) { -1.27 } else { 1.27 };
        (x, h.y_mm + 21.59 - 2.54 * (i / 2) as f64)
    }
}

fn near(a: (f64, f64), b: (f64, f64)) {
    assert!(
        (a.0 - b.0).abs() < 1e-6 && (a.1 - b.1).abs() < 1e-6,
        "{a:?} != {b:?}"
    );
}

fn hdr<'a>(b: &'a Board, n: &str) -> &'a pinboard_core::board::Header {
    b.layout
        .as_ref()
        .unwrap()
        .headers
        .iter()
        .find(|h| h.name == n)
        .unwrap()
}

#[test]
fn documented_placement_matches_eagle_pads() {
    // Expected values come from UNO-TH_Rev3e.brd and MEGA2560_Rev3e.brd: element origin plus the
    // package pad coordinate (rotated by the element rot), pitch 2.54 mm.
    let u = Board::load(root("uno")).unwrap();
    near(place(hdr(&u, "POWER"), 0), (27.94, 2.54)); // pad 1
    near(place(hdr(&u, "POWER"), 7), (45.72, 2.54)); // pad 8
    let ioh = hdr(&u, "IOH");
    assert_eq!(ioh.pins[9], "D8");
    near(place(ioh, 9), (41.656, 50.8)); // R180, pad 1 = D8
    near(place(ioh, 0), (18.796, 50.8)); // pad 10 = SCL

    let m = Board::load(root("mega2560")).unwrap();
    let xio = hdr(&m, "XIO");
    near(place(xio, 0), (93.98, 50.8)); // R270 pad 1
    near(place(xio, 1), (96.52, 50.8)); // pad 2
    near(place(xio, 34), (93.98, 7.62)); // pad 35
    near(place(xio, 35), (96.52, 7.62)); // pad 36
    near(place(hdr(&m, "JP6"), 0), (18.796, 50.8)); // unrotated, pad 1 = SCL
}
