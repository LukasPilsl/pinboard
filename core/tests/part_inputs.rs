//! Input parts through the full circuit stack on an Uno: dip-switch-8, tilt-switch, keypad-4x4,
//! joystick. Every pin sits in its own breadboard row, so a row number names a net.
use pinboard_core::board::Board;
use pinboard_core::circuit::component_loader::ComponentLibrary;
use pinboard_core::circuit::{
    BreadboardPreset, BreadboardSpec, Circuit, CircuitError, CircuitSpec, Hole, Node,
    PlacedComponent, Wire,
};
use pinboard_core::mcu::PinBus;

const GND_ROW: u32 = 30;
const VCC_ROW: u32 = 45;

fn hole(row: u32) -> Node {
    Node::Hole {
        breadboard: 0,
        hole: Hole::strip('a', row),
    }
}

/// A part with pins at the given rows, in the given breadboard column.
fn part(id: &str, comp: &str, col: char, rows: &[u32]) -> PlacedComponent {
    PlacedComponent {
        id: id.into(),
        component: comp.into(),
        holes: rows.iter().map(|r| (0, Hole::strip(col, *r))).collect(),
    }
}

/// `pulldowns` rows get a 10 kOhm resistor to its own GND row (from 30); `pullups` rows one to 5 V (rows from 45).
fn build(
    mut parts: Vec<PlacedComponent>,
    wires: &[(&str, u32)],
    pulldowns: &[u32],
    pullups: &[u32],
) -> Circuit {
    let root = env!("CARGO_MANIFEST_DIR");
    let board = Board::load(format!("{root}/../boards/uno/board.toml")).unwrap();
    let mut lib = ComponentLibrary::scan(format!("{root}/../components")).unwrap();
    let mut r = lib.get("resistor").unwrap().clone();
    r.behavior.set_f64("resistance_ohm", 10_000.0);
    r.component.name = "r10k".into();
    lib.insert(r);
    for (i, row) in pulldowns.iter().enumerate() {
        parts.push(part(
            &format!("pd{i}"),
            "r10k",
            'c',
            &[*row, GND_ROW + i as u32],
        ));
    }
    for (i, row) in pullups.iter().enumerate() {
        parts.push(part(
            &format!("pu{i}"),
            "r10k",
            'd',
            &[*row, VCC_ROW + i as u32],
        ));
    }
    let mut wires: Vec<Wire> = wires
        .iter()
        .map(|(pin, row)| Wire {
            a: Node::BoardPin((*pin).into()),
            b: hole(*row),
        })
        .collect();
    for i in 0..pulldowns.len() as u32 {
        wires.push(Wire {
            a: Node::BoardPin("GND".into()),
            b: hole(GND_ROW + i),
        });
    }
    for i in 0..pullups.len() as u32 {
        wires.push(Wire {
            a: Node::BoardPin("5V".into()),
            b: hole(VCC_ROW + i),
        });
    }
    let spec = CircuitSpec {
        breadboards: vec![BreadboardSpec::new(0, BreadboardPreset::Full)],
        wires,
        components: parts,
    };
    Circuit::build(&board, &lib, &spec).unwrap()
}

fn volts(c: &mut Circuit, row: u32) -> f64 {
    let mut pins = PinBus::new(70);
    c.update(&mut pins).unwrap();
    let st = c.state().unwrap().clone();
    c.voltage(&st, &hole(row)).unwrap()
}

const HIGH: f64 = 4.99;
const LOW: f64 = 0.01;

#[test]
fn dip_each_position_is_an_independent_switch() {
    // a1..a8 in rows 1..8 (all on 5 V), b1..b8 in rows 11..18, each with a pull-down.
    let rows: Vec<u32> = (1..=8).chain(11..=18).collect();
    let a_rows: Vec<u32> = (1..=8).collect();
    let b_rows: Vec<u32> = (11..=18).collect();
    let wires: Vec<(&str, u32)> = a_rows.iter().map(|r| ("5V", *r)).collect();
    let mut c = build(
        vec![part("dip", "dip-switch-8", 'b', &rows)],
        &wires,
        &b_rows,
        &[],
    );
    for r in &b_rows {
        assert!(volts(&mut c, *r) < LOW, "open row {r}");
    }
    for on in [2usize, 5, 8] {
        c.set_input("dip", &format!("sw{on}"), 1.0).unwrap();
    }
    for pos in 1..=8usize {
        let v = volts(&mut c, 10 + pos as u32);
        if [2, 5, 8].contains(&pos) {
            assert!(v > HIGH, "sw{pos} closed: {v} V");
        } else {
            assert!(v < LOW, "sw{pos} open: {v} V");
        }
    }
    c.set_input("dip", "sw5", 0.0).unwrap();
    assert!(volts(&mut c, 15) < LOW);
    assert!(volts(&mut c, 12) > HIGH);
    assert!(matches!(
        c.set_input("dip", "sw9", 1.0),
        Err(CircuitError::UnknownInput { .. })
    ));
}

#[test]
fn tilt_closes_and_opens() {
    let mut c = build(
        vec![part("t", "tilt-switch", 'b', &[1, 2])],
        &[("5V", 1)],
        &[2],
        &[],
    );
    assert!(volts(&mut c, 2) < LOW, "upright: open");
    c.set_input("t", "tilt", 1.0).unwrap();
    assert!(volts(&mut c, 2) > HIGH, "tilted: closed");
    c.set_input("t", "tilt", 0.0).unwrap();
    assert!(volts(&mut c, 2) < LOW);
}

/// Keypad rows 1..4 in breadboard rows 1..4, columns 1..4 in rows 11..14; columns pulled down.
fn keypad(drive_row: u32) -> Circuit {
    let rows: Vec<u32> = (1..=4).chain(11..=14).collect();
    build(
        vec![part("kp", "keypad-4x4", 'b', &rows)],
        &[("5V", drive_row)],
        &[11, 12, 13, 14],
        &[],
    )
}

fn key(r: u32, c: u32) -> String {
    format!("key_r{r}c{c}")
}

#[test]
fn keypad_key_joins_exactly_its_row_and_column() {
    for r in 1..=4u32 {
        let mut c = keypad(r);
        for col in 1..=4u32 {
            assert!(volts(&mut c, 10 + col) < LOW, "nothing pressed");
        }
        // Keys of other rows never reach the driven row.
        for other_r in (1..=4).filter(|x| *x != r) {
            for col in 1..=4u32 {
                c.set_input("kp", &key(other_r, col), 1.0).unwrap();
            }
        }
        for col in 1..=4u32 {
            assert!(volts(&mut c, 10 + col) < LOW, "r{r}: other rows only");
        }
        for other_r in (1..=4).filter(|x| *x != r) {
            for col in 1..=4u32 {
                c.set_input("kp", &key(other_r, col), 0.0).unwrap();
            }
        }
        for col in 1..=4u32 {
            c.set_input("kp", &key(r, col), 1.0).unwrap();
            for probe in 1..=4u32 {
                let v = volts(&mut c, 10 + probe);
                if probe == col {
                    assert!(v > HIGH, "key r{r}c{col}: column {probe} is {v} V");
                } else {
                    assert!(v < LOW, "key r{r}c{col}: column {probe} is {v} V");
                }
            }
            c.set_input("kp", &key(r, col), 0.0).unwrap();
        }
    }
}

#[test]
fn keypad_keys_sharing_a_row_or_column_work_together() {
    // Same row: r1c1 and r1c3 give columns 1 and 3.
    let mut c = keypad(1);
    c.set_input("kp", &key(1, 1), 1.0).unwrap();
    c.set_input("kp", &key(1, 3), 1.0).unwrap();
    let cols: Vec<bool> = (1..=4).map(|j| volts(&mut c, 10 + j) > HIGH).collect();
    assert_eq!(cols, [true, false, true, false]);
    // Same column: r1c2 and r3c2 join rows 1 and 3 through column 2.
    let mut c = keypad(1);
    c.set_input("kp", &key(1, 2), 1.0).unwrap();
    c.set_input("kp", &key(3, 2), 1.0).unwrap();
    assert!(volts(&mut c, 12) > HIGH);
    assert!(
        volts(&mut c, 3) > HIGH,
        "row 3 reaches 5 V through column 2"
    );
    assert!(volts(&mut c, 11) < LOW && volts(&mut c, 13) < LOW);
}

/// Joystick pins gnd, vcc, vrx, vry, sw in rows 1..5. vrx to A0, vry to A1, sw pulled up.
fn joystick() -> Circuit {
    build(
        vec![part("js", "joystick", 'b', &[1, 2, 3, 4, 5])],
        &[("GND", 1), ("5V", 2), ("A0", 3), ("A1", 4)],
        &[],
        &[5],
    )
}

/// 10-bit ADC code of a voltage on a 5 V reference.
fn adc(v: f32) -> i32 {
    (f64::from(v) / 5.0 * 1023.0).round() as i32
}

#[test]
fn joystick_axes_map_to_adc_values_and_centre_is_512() {
    let mut c = joystick();
    let mut pins = PinBus::new(70);
    c.update(&mut pins).unwrap();
    // Centred: 2.5 V on both axes, ADC 512 +- 2 (analogRead(2.5 V) = 511.5).
    assert!((adc(pins.read_analog(14)) - 512).abs() <= 1);
    assert!((adc(pins.read_analog(15)) - 512).abs() <= 1);
    for (x, y, ex, ey) in [
        (0.0, 1.0, 0, 1023),
        (1.0, 0.0, 1023, 0),
        (0.25, 0.75, 256, 767),
    ] {
        c.set_input("js", "x", x).unwrap();
        c.set_input("js", "y", y).unwrap();
        c.update(&mut pins).unwrap();
        assert!((adc(pins.read_analog(14)) - ex).abs() <= 1, "x {x}");
        assert!((adc(pins.read_analog(15)) - ey).abs() <= 1, "y {y}");
    }
    // The axes are independent: moving x leaves y where it was.
    c.set_input("js", "x", 0.5).unwrap();
    c.update(&mut pins).unwrap();
    assert!((adc(pins.read_analog(15)) - 767).abs() <= 1);
}

#[test]
fn joystick_button_pulls_sw_to_ground() {
    let mut c = joystick();
    assert!(volts(&mut c, 5) > HIGH, "released: pulled up");
    c.set_input("js", "sw", 1.0).unwrap();
    assert!(volts(&mut c, 5) < LOW, "pressed: grounded");
    c.set_input("js", "sw", 0.0).unwrap();
    assert!(volts(&mut c, 5) > HIGH);
}
