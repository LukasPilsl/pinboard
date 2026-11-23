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
    assert!(!m.is_unverified("pins"));
}

const HEAD: &str = "name='x'\nmcu='m'\ndigital_pins=2\nanalog_pins=1\n";

/// Two digital pins plus one analog pin, with `extra` appended as a pin table.
fn with_pin(extra: &str) -> String {
    format!(
        "{HEAD}[[pins]]\nname='D0'\ndigital=0\nport='D'\nbit=0\n[[pins]]\nname='D1'\ndigital=1\nport='D'\nbit=1\n[[pins]]\nname='A0'\ndigital=2\nport='C'\nbit=0\nanalog=0\n{extra}"
    )
}

fn invalid_msgs(s: &str) -> Vec<String> {
    match Board::from_toml_str(s) {
        Err(BoardError::Invalid(e)) => e,
        other => panic!("expected Invalid, got {other:?}"),
    }
}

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

#[test]
fn malformed_toml_is_parse_error() {
    assert!(matches!(
        Board::from_toml_str("name = "),
        Err(BoardError::Parse(_))
    ));
}

#[test]
fn unknown_field_is_rejected() {
    let s = format!("{HEAD}bogus = 1\nunverified = [\"pins\"]\n");
    assert!(matches!(
        Board::from_toml_str(&s),
        Err(BoardError::Parse(_))
    ));
    let s = with_pin("speed = 3\n");
    assert!(matches!(
        Board::from_toml_str(&s),
        Err(BoardError::Parse(_))
    ));
}

#[test]
fn bit_above_7_is_rejected() {
    Board::from_toml_str(&with_pin("")).unwrap();
    let s = format!("{HEAD}[[pins]]\nname='D0'\ndigital=0\nport='D'\nbit=8\n[[pins]]\nname='D1'\ndigital=1\nport='D'\nbit=1\n[[pins]]\nname='A0'\ndigital=2\nport='C'\nbit=0\nanalog=0\n");
    let e = invalid_msgs(&s);
    assert!(e.iter().any(|m| m.contains("bit 8 must be 0-7")), "{e:?}");
}

#[test]
fn bad_port_is_rejected() {
    for bad in ["a", "M", "DD", ""] {
        let s = format!("{HEAD}[[pins]]\nname='D0'\ndigital=0\nport='{bad}'\nbit=0\n[[pins]]\nname='D1'\ndigital=1\nport='D'\nbit=1\n[[pins]]\nname='A0'\ndigital=2\nport='C'\nbit=0\nanalog=0\n");
        let e = invalid_msgs(&s);
        assert!(
            e.iter()
                .any(|m| m.contains("must be one uppercase letter A-L")),
            "{bad:?}: {e:?}"
        );
    }
}

#[test]
fn uart_index_must_be_below_uarts() {
    let ok =format!("{HEAD}uarts=1\n[[pins]]\nname='D0'\ndigital=0\nport='D'\nbit=0\nuart={{ n=0, role='rx' }}\n[[pins]]\nname='D1'\ndigital=1\nport='D'\nbit=1\n[[pins]]\nname='A0'\ndigital=2\nport='C'\nbit=0\nanalog=0\n");
    Board::from_toml_str(&ok).unwrap();
    let bad = format!("{HEAD}uarts=1\n[[pins]]\nname='D0'\ndigital=0\nport='D'\nbit=0\nuart={{ n=1, role='rx' }}\n[[pins]]\nname='D1'\ndigital=1\nport='D'\nbit=1\n[[pins]]\nname='A0'\ndigital=2\nport='C'\nbit=0\nanalog=0\n");
    let e = invalid_msgs(&bad);
    assert!(
        e.iter()
            .any(|m| m.contains("uart.n 1 must be below uarts 1")),
        "{e:?}"
    );
    let table = format!("{HEAD}uarts=1\n[[pins]]\nname='D0'\ndigital=0\nport='D'\nbit=0\n[pins.uart]\nn=3\nrole='rx'\n[[pins]]\nname='D1'\ndigital=1\nport='D'\nbit=1\n[[pins]]\nname='A0'\ndigital=2\nport='C'\nbit=0\nanalog=0\n");
    assert!(invalid_msgs(&table).iter().any(|m| m.contains("uart.n 3")));
}

#[test]
fn enum_values_are_enforced() {
    // uart role: lowercase only.
    let s = with_pin("");
    let bad_role = s.replace("analog=0\n", "analog=0\nuart={ n=0, role='TX' }\n");
    assert!(matches!(
        Board::from_toml_str(&bad_role),
        Err(BoardError::Parse(_))
    ));
    // pwm channel: uppercase A/B/C only.
    let bad_pwm = s.replace("analog=0\n", "analog=0\npwm={ timer=1, channel='D' }\n");
    assert!(matches!(
        Board::from_toml_str(&bad_pwm),
        Err(BoardError::Parse(_))
    ));
    let good_pwm = s.replace("analog=0\n", "analog=0\npwm={ timer=1, channel='B' }\n");
    Board::from_toml_str(&good_pwm).unwrap();
    // spi: mosi/miso/sck/ss; i2c: sda/scl.
    let bad_spi = s.replace("bit=0\nanalog=0\n", "bit=0\nanalog=0\nspi='MOSI'\n");
    assert!(matches!(
        Board::from_toml_str(&bad_spi),
        Err(BoardError::Parse(_))
    ));
    let bad_i2c = s.replace("bit=0\nanalog=0\n", "bit=0\nanalog=0\ni2c='sck'\n");
    assert!(matches!(
        Board::from_toml_str(&bad_i2c),
        Err(BoardError::Parse(_))
    ));
    let good = s.replace("bit=0\nanalog=0\n", "bit=0\nanalog=0\ni2c='sda'\n");
    Board::from_toml_str(&good).unwrap();
}

/// A Mega-shaped board: 54 digital pins (D0..D53) and 16 analog pins (A0..A15) at 54..69,
/// 70 pins in total. `analog3_index` overrides the digital index of A3.
fn mega_toml(analog3_index: u32) -> String {
    let mut s =
        String::from("name='m'\nmcu='ATmega2560'\ndigital_pins=54\nanalog_pins=16\nuarts=4\n");
    for i in 0..54u32 {
        let port = char::from(b'A' + (i / 8) as u8);
        s += &format!(
            "[[pins]]\nname='D{i}'\ndigital={i}\nport='{port}'\nbit={}\n",
            i % 8
        );
    }
    for n in 0..16u32 {
        let idx = if n == 3 { analog3_index } else { 54 + n };
        let port = if n < 8 { 'K' } else { 'L' };
        s += &format!(
            "[[pins]]\nname='A{n}'\ndigital={idx}\nport='{port}'\nbit={}\nanalog={n}\n",
            n % 8
        );
    }
    s
}

#[test]
fn mega_sized_board_analog_index() {
    Board::from_toml_str(&mega_toml(57)).unwrap();
    let e = invalid_msgs(&mega_toml(70));
    assert!(
        e.iter()
            .any(|m| m.contains("analog channel 3 (A3) must be digital 57, got 70")),
        "{e:?}"
    );
}

#[test]
fn bad_unverified_path_is_rejected() {
    let base = with_pin("");
    // Valid entries: board field, nested field, and pin field of an existing pin.
    let ok = base.replace(
        "analog_pins=1\n",
        "analog_pins=1\nunverified=['memory.flash_bytes','pins.D0.port','pins.A0.uart.n']\n",
    );
    Board::from_toml_str(&ok).unwrap();
    // Unknown board field.
    let bad_field = base.replace(
        "analog_pins=1\n",
        "analog_pins=1\nunverified=['memory.flash_size']\n",
    );
    let e = invalid_msgs(&bad_field);
    assert!(
        e.iter().any(|m| m.contains("\"memory.flash_size\"")),
        "{e:?}"
    );
    // Unknown pin field.
    let bad_pin_field = base.replace(
        "analog_pins=1\n",
        "analog_pins=1\nunverified=['pins.D0.colour']\n",
    );
    assert!(invalid_msgs(&bad_pin_field)
        .iter()
        .any(|m| m.contains("pins.D0.colour")));
    // Pin that does not exist.
    let bad_pin = base.replace(
        "analog_pins=1\n",
        "analog_pins=1\nunverified=['pins.D9.port']\n",
    );
    assert!(invalid_msgs(&bad_pin)
        .iter()
        .any(|m| m.contains("pins.D9.port")));
    // Bare pin name is not a valid entry.
    let bare = base.replace("analog_pins=1\n", "analog_pins=1\nunverified=['pins.D0']\n");
    assert!(invalid_msgs(&bare).iter().any(|m| m.contains("pins.D0")));
}
