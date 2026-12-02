//! K1 parts through the full circuit stack on an Uno: diode, diode-schottky, diode-zener,
//! switch-toggle, switch-slide, tmp36 (known answers from docs/component-catalog.md section 5).
use pinboard_core::board::Board;
use pinboard_core::circuit::component_loader::ComponentLibrary;
use pinboard_core::circuit::{
    BreadboardPreset, BreadboardSpec, Circuit, CircuitSpec, Hole, Node, PlacedComponent, Wire,
};
use pinboard_core::mcu::PinBus;

fn board_lib() -> (Board, ComponentLibrary) {
    let root = env!("CARGO_MANIFEST_DIR");
    (
        Board::load(format!("{root}/../boards/uno/board.toml")).unwrap(),
        ComponentLibrary::scan(format!("{root}/../components")).unwrap(),
    )
}

fn hole(row: u32) -> Node {
    Node::Hole {
        breadboard: 0,
        hole: Hole::strip('a', row),
    }
}

/// Part i sits in column `b`+i, one row number per pin (rows are nets). Wires go to column `a`.
fn build(parts: &[(&str, &str, &[u32])], wires: &[(&str, u32)]) -> Circuit {
    let (board, lib) = board_lib();
    let spec = CircuitSpec {
        breadboards: vec![BreadboardSpec::new(0, BreadboardPreset::Full)],
        wires: wires
            .iter()
            .map(|(pin, row)| Wire {
                a: Node::BoardPin((*pin).into()),
                b: hole(*row),
            })
            .collect(),
        components: parts
            .iter()
            .enumerate()
            .map(|(i, (id, comp, rows))| PlacedComponent {
                id: (*id).into(),
                component: (*comp).into(),
                holes: rows
                    .iter()
                    .map(|r| (0, Hole::strip((b'b' + i as u8) as char, *r)))
                    .collect(),
            })
            .collect(),
    };
    Circuit::build(&board, &lib, &spec).unwrap()
}

fn volts(c: &mut Circuit, row: u32) -> f64 {
    let mut pins = PinBus::new(70);
    c.update(&mut pins).unwrap();
    let st = c.state().unwrap().clone();
    c.voltage(&st, &hole(row)).unwrap()
}

fn ma(c: &mut Circuit, id: &str) -> f64 {
    let mut pins = PinBus::new(70);
    c.update(&mut pins).unwrap();
    c.state().unwrap().component_ma[id]
}

fn near(a: f64, b: f64, rel: f64) {
    assert!((a - b).abs() <= rel * b.abs().max(1e-9), "{a} vs {b}");
}

/// 5 V -> row 1, resistor 1..2, diode 2 -> 3, row 3 to GND (`flip` reverses the diode).
fn diode_rig(comp: &str, r: &str, flip: bool) -> Circuit {
    let d: &[u32] = if flip { &[3, 2] } else { &[2, 3] };
    build(
        &[("r1", r, &[1, 2]), ("d1", comp, d)],
        &[("5V", 1), ("GND", 3)],
    )
}

#[test]
fn diode_forward_drop_and_reverse_block() {
    // Shipped 1N4148 fit: 0.62 V + 8 ohm behind the default 220 ohm resistor:
    // (5 - 0.62)/228 = 19.21 mA, diode drop 0.62 + 19.21 mA * 8 ohm = 0.774 V.
    let mut c = diode_rig("diode", "resistor", false);
    near(ma(&mut c, "d1"), 19.21, 0.01);
    near(volts(&mut c, 2), 0.774, 0.01);
    let mut c = diode_rig("diode", "resistor", true);
    assert!(ma(&mut c, "d1").abs() < 1e-6);
    near(volts(&mut c, 2), 5.0, 1e-4);
}

#[test]
fn diode_drop_at_5ma_matches_shockley_1n4148() {
    // Analytic 1N4148 (Is 2.52 nA, n 1.752) at 5 mA: 0.657 V. Resistor sized for 5 mA.
    let (board, lib) = board_lib();
    let mut lib = lib;
    let mut r = lib.get("resistor").unwrap().clone();
    r.behavior.set_f64("resistance_ohm", 868.0);
    r.component.name = "r868".into();
    lib.insert(r);
    let spec = CircuitSpec {
        breadboards: vec![BreadboardSpec::new(0, BreadboardPreset::Full)],
        wires: vec![
            Wire {
                a: Node::BoardPin("5V".into()),
                b: hole(1),
            },
            Wire {
                a: Node::BoardPin("GND".into()),
                b: hole(3),
            },
        ],
        components: vec![
            PlacedComponent {
                id: "r1".into(),
                component: "r868".into(),
                holes: vec![(0, Hole::strip('b', 1)), (0, Hole::strip('b', 2))],
            },
            PlacedComponent {
                id: "d1".into(),
                component: "diode".into(),
                holes: vec![(0, Hole::strip('c', 2)), (0, Hole::strip('c', 3))],
            },
        ],
    };
    let mut c = Circuit::build(&board, &lib, &spec).unwrap();
    near(ma(&mut c, "d1"), 5.0, 0.01);
    assert!((volts(&mut c, 2) - 0.657).abs() < 0.01);
}

#[test]
fn schottky_forward_and_reverse() {
    // 5 V - 220 (default resistor) - Schottky 0.3 V + 1 ohm: (5 - 0.3)/221 = 21.3 mA.
    let mut c = diode_rig("diode-schottky", "resistor", false);
    near(ma(&mut c, "d1"), 4.7 / 221.0 * 1e3, 0.01);
    near(volts(&mut c, 2), 0.3 + 0.0213, 0.02);
    let mut c = diode_rig("diode-schottky", "resistor", true);
    assert!(ma(&mut c, "d1").abs() < 1e-6);
}

#[test]
fn zener_clamps_reverse_and_conducts_forward() {
    // 5 V - 220 - zener reversed (anode at GND): 5 V rail is below 5.1 V, no breakdown.
    let mut c = diode_rig("diode-zener", "resistor", true);
    assert!(ma(&mut c, "d1").abs() < 1e-6);
    near(volts(&mut c, 2), 5.0, 1e-4);
    // Forward: 0.7 V diode, 4.3/221 = 19.5 mA.
    let mut c = diode_rig("diode-zener", "resistor", false);
    near(ma(&mut c, "d1"), 4.3 / 221.0 * 1e3, 0.01);
}

#[test]
fn zener_clamps_a_higher_supply() {
    // VIN is 5 V in the default options; raise it through the solver options to 12 V.
    let (board, lib) = board_lib();
    let spec = CircuitSpec {
        breadboards: vec![BreadboardSpec::new(0, BreadboardPreset::Full)],
        wires: vec![
            Wire {
                a: Node::BoardPin("VIN".into()),
                b: hole(1),
            },
            Wire {
                a: Node::BoardPin("GND".into()),
                b: hole(3),
            },
        ],
        components: vec![
            PlacedComponent {
                id: "r1".into(),
                component: "resistor".into(),
                holes: vec![(0, Hole::strip('b', 1)), (0, Hole::strip('b', 2))],
            },
            PlacedComponent {
                id: "z1".into(),
                component: "diode-zener".into(),
                holes: vec![(0, Hole::strip('c', 3)), (0, Hole::strip('c', 2))],
            },
        ],
    };
    let o = pinboard_core::circuit::solver::SolverOptions {
        vin: 12.0,
        ..Default::default()
    };
    let mut c = Circuit::build_with(&board, &lib, &spec, o).unwrap();
    // 12 V - 220 - 5.1 V zener: node = 5.1 V (+ 1 ohm * 31 mA), I = 6.9/221 A.
    near(volts(&mut c, 2), 5.1, 0.01);
    near(ma(&mut c, "r1"), 6.9 / 221.0 * 1e3, 0.02);
}

/// D2 reads the switch with the internal pull-up: switch from D2 to GND.
fn pullup_pin(c: &mut Circuit) -> bool {
    let mut pins = PinBus::new(70);
    pins.set_mcu(2, false, false, true);
    c.update(&mut pins).unwrap();
    pins.read_pin(2)
}

#[test]
fn toggle_switch_reads_high_open_low_closed() {
    let mut c = build(
        &[("s1", "switch-toggle", &[1, 2])],
        &[("D2", 1), ("GND", 2)],
    );
    assert!(pullup_pin(&mut c)); // default open
    c.set_input("s1", "position", 1.0).unwrap();
    assert!(!pullup_pin(&mut c));
    c.set_input("s1", "position", 0.0).unwrap();
    assert!(pullup_pin(&mut c));
    assert!(c.set_input("s1", "bogus", 1.0).is_err());
}

#[test]
fn slide_switch_selects_a_or_b() {
    // com to D2 (pull-up), a to GND, b open: position 0 low, position 1 high.
    let mut c = build(
        &[("s1", "switch-slide", &[1, 2, 3])],
        &[("D2", 1), ("GND", 2)],
    );
    assert!(!pullup_pin(&mut c));
    c.set_input("s1", "position", 1.0).unwrap();
    assert!(pullup_pin(&mut c));
    // b to GND instead: reversed.
    let mut c = build(
        &[("s1", "switch-slide", &[1, 2, 3])],
        &[("D2", 1), ("GND", 3)],
    );
    assert!(pullup_pin(&mut c));
    c.set_input("s1", "position", 1.0).unwrap();
    assert!(!pullup_pin(&mut c));
}

#[test]
fn switch_divider_open_and_closed() {
    // 5 V - 10k (resistor part default 220: use as is) - mid - switch - GND via two resistors:
    // closed: mid = 5 * R2/(R1+R2) with R1 = R2 = 220 ohm.
    let mut c = build(
        &[
            ("r1", "resistor", &[1, 2]),
            ("s1", "switch-toggle", &[2, 3]),
            ("r2", "resistor", &[3, 4]),
        ],
        &[("5V", 1), ("GND", 4)],
    );
    near(volts(&mut c, 2), 5.0, 1e-4); // open
    c.set_input("s1", "position", 1.0).unwrap();
    near(volts(&mut c, 2), 2.5, 1e-3); // closed
}

fn tmp36_rig() -> Circuit {
    build(
        &[("t1", "tmp36", &[1, 2, 3])],
        &[("5V", 1), ("A0", 2), ("GND", 3)],
    )
}

fn analog(c: &mut Circuit) -> f64 {
    let mut pins = PinBus::new(70);
    c.update(&mut pins).unwrap();
    f64::from(pins.read_analog(14))
}

#[test]
fn tmp36_known_temperatures() {
    let mut c = tmp36_rig();
    // Default 25 C: 0.750 V, analogRead 153.
    let v = analog(&mut c);
    assert!((v - 0.75).abs() < 1e-3, "{v}");
    assert_eq!((v / 5.0 * 1023.0).round() as i32, 153);
    for (slider, volts) in [
        (40.0 / 165.0, 0.5), // 0 C
        (0.0, 0.1),          // -40 C
        (1.0, 1.75),         // 125 C
        (90.0 / 165.0, 1.0), // 50 C
    ] {
        c.set_input("t1", "temperature", slider).unwrap();
        let v = analog(&mut c);
        assert!((v - volts).abs() < 1e-3, "slider {slider}: {v} vs {volts}");
    }
}

#[test]
fn tmp36_needs_supply_of_2v7() {
    // Powered from 3.3 V: works. Unpowered (vcc to GND): out floats, reads 0, no panic.
    let mut c = build(
        &[("t1", "tmp36", &[1, 2, 3])],
        &[("3V3", 1), ("A0", 2), ("GND", 3)],
    );
    let v = analog(&mut c);
    assert!((v - 0.75).abs() < 1e-3, "{v}");
    let mut c = build(
        &[("t1", "tmp36", &[1, 2, 3])],
        &[("GND", 1), ("A0", 2), ("GND", 3)],
    );
    let v = analog(&mut c);
    assert!(v.abs() < 1e-3, "{v}");
}
