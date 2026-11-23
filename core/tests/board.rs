use pinboard_core::board::{Board, BoardError};

fn root(p: &str) -> String {
    format!("{}/../boards/{p}/board.toml", env!("CARGO_MANIFEST_DIR"))
}

#[test]
fn loads_placeholders() {
    let u = Board::load(root("uno")).unwrap();
    assert_eq!((u.digital_pins, u.analog_pins), (14, 6));
    let m = Board::load(root("mega2560")).unwrap();
    assert_eq!((m.digital_pins, m.analog_pins), (54, 16));
    assert!(m.is_unverified("pins"));
}

const HEAD: &str = "name='x'\nmcu='m'\ndigital_pins=2\nanalog_pins=1\n";

#[test]
fn accepts_good_pins() {
    let s = format!("{HEAD}[[pins]]\nname='D0'\ndigital=0\nport='D'\nbit=0\n[[pins]]\nname='D1'\ndigital=1\nport='D'\nbit=1\n[[pins]]\nname='A0'\ndigital=2\nport='C'\nbit=0\nanalog=0\n");
    Board::from_toml_str(&s).unwrap();
}

#[test]
fn rejects_bad_analog_mapping_and_duplicates() {
    let s = format!("{HEAD}[[pins]]\nname='D0'\ndigital=0\nport='D'\nbit=0\n[[pins]]\nname='D0'\ndigital=1\nport='D'\nbit=0\n[[pins]]\nname='A0'\ndigital=5\nport='C'\nbit=0\nanalog=0\n");
    match Board::from_toml_str(&s) {
        Err(BoardError::Invalid(e)) => {
            assert!(e.iter().any(|m| m.contains("duplicate pin name")));
            assert!(e.iter().any(|m| m.contains("must be digital 2")));
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn rejects_empty_pins_unless_unverified() {
    assert!(Board::from_toml_str(HEAD).is_err());
}
