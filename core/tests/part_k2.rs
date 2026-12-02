//! K2 floating voltage source: batteries and the bench power supply through the full circuit stack on
//! an Uno. Known answers are hand-computed from the TOML numbers (battery-9v 9 V / 1.5 ohm,
//! battery-2xaa 3 V / 0.3 ohm, battery-4xaa 6 V / 0.6 ohm, CR2032 3 V / 15 ohm, supply 12 V max / 0.05 ohm).
use pinboard_core::board::Board;
use pinboard_core::circuit::component_loader::ComponentLibrary;
use pinboard_core::circuit::{
    BreadboardPreset, BreadboardSpec, Circuit, CircuitSpec, Hole, Node, PlacedComponent, Wire,
};
use pinboard_core::mcu::PinBus;

fn board_lib() -> (Board, ComponentLibrary) {
    let root = env!("CARGO_MANIFEST_DIR");
    let mut lib = ComponentLibrary::scan(format!("{root}/../components")).unwrap();
    // Derived test parts: a 1.5 V cell, a 100 ohm and 1 kohm and 2 kohm resistor, a 2 V LED.
    let mut cell = lib.get("battery-2xaa").unwrap().clone();
    cell.component.name = "cell15".into();
    cell.behavior.set_f64("voltage_v", 1.5);
    cell.behavior.set_f64("internal_resistance_ohm", 0.15);
    lib.insert(cell);
    for (name, ohm) in [
        ("r100", 100.0),
        ("r1k", 1000.0),
        ("r2k", 2000.0),
        ("r470", 470.0),
    ] {
        let mut r = lib.get("resistor").unwrap().clone();
        r.component.name = name.into();
        r.behavior.set_f64("resistance_ohm", ohm);
        lib.insert(r);
    }
    let mut led = lib.get("led").unwrap().clone();
    led.component.name = "led2v".into();
    led.behavior.set_f64("forward_voltage_v", 2.0);
    lib.insert(led);
    (
        Board::load(format!("{root}/../boards/uno/board.toml")).unwrap(),
        lib,
    )
}

fn node(s: &str) -> Node {
    match s.strip_prefix('r').and_then(|n| n.parse::<u32>().ok()) {
        Some(row) => Node::Hole {
            breadboard: 0,
            hole: Hole::strip('a', row),
        },
        None => Node::BoardPin(s.into()),
    }
}

/// Part i sits in column `b`+i, one row number per pin (rows are nets). Wires join board pins
/// (`"5V"`, `"GND"`, `"A0"`) or rows (`"r3"`); wire ends are written like that.
fn try_build(
    lib: ComponentLibrary,
    parts: &[(&str, &str, &[u32])],
    wires: &[(&str, &str)],
) -> Result<Circuit, pinboard_core::circuit::CircuitError> {
    let (board, _) = board_lib();
    let spec = CircuitSpec {
        breadboards: vec![BreadboardSpec::new(0, BreadboardPreset::Full)],
        wires: wires
            .iter()
            .map(|(a, b)| Wire {
                a: node(a),
                b: node(b),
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
    Circuit::build(&board, &lib, &spec)
}

fn build(parts: &[(&str, &str, &[u32])], wires: &[(&str, &str)]) -> Circuit {
    try_build(board_lib().1, parts, wires).unwrap()
}

fn solve(c: &mut Circuit) -> pinboard_core::circuit::CircuitState {
    let mut pins = PinBus::new(70);
    c.update(&mut pins).unwrap();
    c.state().unwrap().clone()
}

fn v(c: &Circuit, st: &pinboard_core::circuit::CircuitState, row: u32) -> Option<f64> {
    c.voltage(st, &node(&format!("r{row}")))
}

fn near(a: f64, b: f64, rel: f64) {
    assert!((a - b).abs() <= rel * b.abs().max(1e-9), "{a} vs {b}");
}

#[test]
fn nine_volt_battery_into_1k_load() {
    // 9 / (1000 + 1.5) = 8.98652 mA; terminal 8.98652 V; minus is the island reference (0 V).
    let mut c = build(
        &[("b1", "battery-9v", &[1, 2]), ("r1", "r1k", &[1, 2])],
        &[],
    );
    let st = solve(&mut c);
    near(st.component_ma["r1"], 9.0 / 1001.5 * 1e3, 1e-6);
    near(st.component_ma["b1"], 9.0 / 1001.5 * 1e3, 1e-6);
    near(v(&c, &st, 1).unwrap(), 9.0 * 1000.0 / 1001.5, 1e-6);
    assert!(v(&c, &st, 2).unwrap().abs() < 1e-9);
    near(st.part_outputs["b1"]["volts"], 9.0 * 1000.0 / 1001.5, 1e-6);
    assert!(st.floating_nets.is_empty() && st.overloaded_sources.is_empty());
}

#[test]
fn battery_in_series_with_led_and_resistor_island() {
    // No board connection at all: 9 V - 470 - LED 2.0 V / 1 ohm - back: (9 - 2) / (1.5 + 470 + 1).
    let mut c = build(
        &[
            ("b1", "battery-9v", &[1, 3]),
            ("r1", "r470", &[1, 2]),
            ("d1", "led2v", &[2, 3]),
        ],
        &[],
    );
    let st = solve(&mut c);
    near(st.component_ma["d1"], 7.0 / 472.5 * 1e3, 1e-4);
    assert!(st.led_brightness["d1"] > 0.5);
    assert!(st.floating_nets.is_empty());
}

#[test]
fn battery_minus_on_board_gnd_powers_led_from_nine_volt_rail() {
    // Common case: minus wired to GND, plus 9 V above it. The Uno's own rails are unaffected.
    let mut c = build(
        &[
            ("b1", "battery-9v", &[1, 3]),
            ("r1", "r470", &[1, 2]),
            ("d1", "led2v", &[2, 3]),
        ],
        &[("GND", "r3")],
    );
    let st = solve(&mut c);
    near(st.component_ma["d1"], 7.0 / 472.5 * 1e3, 1e-4);
    // Plus node: 9 V minus the drop over 1.5 ohm.
    let i = 7.0 / 472.5;
    near(v(&c, &st, 1).unwrap(), 9.0 - i * 1.5, 1e-6);
    assert!(v(&c, &st, 3).unwrap().abs() < 1e-9);
    assert!(st.overloaded_sources.is_empty());
}

#[test]
fn batteries_in_series_add_and_in_parallel_share() {
    // 3 V (0.3) + 1.5 V (0.15) in series into 100 ohm: 4.5 / 100.45 A.
    let mut c = build(
        &[
            ("a", "battery-2xaa", &[1, 2]),
            ("b", "cell15", &[2, 3]),
            ("r1", "r100", &[1, 3]),
        ],
        &[],
    );
    // plus of a at row 1, minus of a joins plus of b (row 2), minus of b at row 3: load across 1..3.
    let st = solve(&mut c);
    near(st.component_ma["r1"], 4.5 / 100.45 * 1e3, 1e-6);
    // Parallel pair of 2xAA (3 V, 0.3 ohm each): 3 V behind 0.15 ohm, into 100 ohm.
    let mut c = build(
        &[
            ("a", "battery-2xaa", &[1, 2]),
            ("b", "battery-2xaa", &[1, 2]),
            ("r1", "r100", &[1, 2]),
        ],
        &[],
    );
    let st = solve(&mut c);
    near(st.component_ma["r1"], 3.0 / 100.15 * 1e3, 1e-6);
    near(st.component_ma["a"], st.component_ma["b"], 1e-9);
    // Unequal parallel (Millman): 3 V/0.3 and 6 V/0.6 into 100 ohm = 20 / 5.01 V.
    let mut c = build(
        &[
            ("a", "battery-2xaa", &[1, 2]),
            ("b", "battery-4xaa", &[1, 2]),
            ("r1", "r100", &[1, 2]),
        ],
        &[],
    );
    let st = solve(&mut c);
    near(v(&c, &st, 1).unwrap(), 20.0 / 5.01, 1e-6);
    // The mismatch is a fight: 3 V cell is charged by 1 V, 6 V pack drops 2 V of 6 (over a quarter).
    assert_eq!(st.overloaded_sources.len(), 2);
}

#[test]
fn two_2xaa_in_series_equal_one_4xaa() {
    let rig = |parts: &[(&str, &str, &[u32])]| {
        let mut c = build(parts, &[]);
        solve(&mut c).component_ma["r1"]
    };
    let series = rig(&[
        ("a", "battery-2xaa", &[1, 2]),
        ("b", "battery-2xaa", &[2, 3]),
        ("r1", "r100", &[1, 3]),
    ]);
    let single = rig(&[("a", "battery-4xaa", &[1, 3]), ("r1", "r100", &[1, 3])]);
    near(series, single, 1e-9);
    near(single, 6.0 / 100.6 * 1e3, 1e-6);
}

#[test]
fn battery_across_usb_rail_reports_conflict_without_nan() {
    // 9 V battery directly across the 5 V rail and GND: finite result, flagged overloaded.
    // Battery current (9 - 5) / 1.5 = 2666.7 mA out of plus into the rail.
    let mut c = build(
        &[("b1", "battery-9v", &[1, 2])],
        &[("5V", "r1"), ("GND", "r2")],
    );
    let st = solve(&mut c);
    near(st.component_ma["b1"], 4.0 / 1.5 * 1e3, 1e-6);
    near(v(&c, &st, 1).unwrap(), 5.0, 1e-9);
    assert_eq!(st.overloaded_sources, vec!["b1".to_string()]);
    assert!(st.net_voltages.iter().flatten().all(|x| x.is_finite()));
    // A coin cell on the rail is charged instead: (3 - 5) / 15 = -133.3 mA, also flagged.
    let mut c = build(
        &[("b1", "battery-coin-cr2032", &[1, 2])],
        &[("5V", "r1"), ("GND", "r2")],
    );
    let st = solve(&mut c);
    near(st.component_ma["b1"], -2.0 / 15.0 * 1e3, 1e-6);
    assert_eq!(st.overloaded_sources, vec!["b1".to_string()]);
    // A battery with a light load on the same net as a stiffer rail is not flagged when close:
    // 4xaa (6 V) on a 5 V rail pulls (5 - 6)/0.6 -> 1.67 A, drop 1 V of 6 V = 17 percent: fine.
    let mut c = build(
        &[("b1", "battery-4xaa", &[1, 2])],
        &[("5V", "r1"), ("GND", "r2")],
    );
    let st = solve(&mut c);
    near(st.component_ma["b1"], 1.0 / 0.6 * 1e3, 1e-6);
    assert!(st.overloaded_sources.is_empty());
}

#[test]
fn shorted_battery_is_flagged_and_finite() {
    let mut c = build(&[("b1", "battery-9v", &[1, 2])], &[("r1", "r2")]);
    let st = solve(&mut c);
    near(st.component_ma["b1"], 9.0 / 1.5 * 1e3, 1e-6);
    assert_eq!(st.overloaded_sources, vec!["b1".to_string()]);
}

#[test]
fn lone_battery_and_lone_resistor_island_are_graceful() {
    // A battery with nothing else: no singular matrix, no NaN, minus is 0 V and plus 9 V, no load.
    let mut c = build(&[("b1", "battery-9v", &[1, 2])], &[]);
    let st = solve(&mut c);
    near(v(&c, &st, 1).unwrap(), 9.0, 1e-9);
    assert!(v(&c, &st, 2).unwrap().abs() < 1e-9);
    assert!(st.component_ma["b1"].abs() < 1e-6);
    assert!(st.overloaded_sources.is_empty());
    // A resistor island with no source at all stays reported floating (no reference).
    let mut c = build(&[("r1", "r1k", &[1, 2])], &[]);
    let st = solve(&mut c);
    assert!(!st.floating_nets.is_empty());
    assert!(v(&c, &st, 1).is_none());
    // Battery island plus a separate floating resistor island in one circuit.
    let mut c = build(
        &[("b1", "battery-9v", &[1, 2]), ("r1", "r1k", &[3, 4])],
        &[],
    );
    let st = solve(&mut c);
    near(v(&c, &st, 1).unwrap(), 9.0, 1e-9);
    assert!(v(&c, &st, 3).is_none());
    assert_eq!(st.floating_nets.len(), 2);
}

#[test]
fn pin_reads_battery_divided_voltage() {
    // 9 V battery, minus on GND; 2k from plus to A0, 1k from A0 to GND: 9 * 1000 / (3000 + 1.5).
    let mut c = build(
        &[
            ("b1", "battery-9v", &[1, 3]),
            ("r1", "r2k", &[1, 2]),
            ("r2", "r1k", &[2, 3]),
        ],
        &[("GND", "r3"), ("A0", "r2")],
    );
    let mut pins = PinBus::new(70);
    c.update(&mut pins).unwrap();
    let want = 9.0 * 1000.0 / 3001.5;
    let got = f64::from(pins.read_analog(14));
    assert!((got - want).abs() < 1e-3, "{got} vs {want}");
    // The ADC sees ~3 V: code 1024 * 3 / 5 = 614 (truncated).
    assert!((got / 5.0 * 1024.0).floor() >= 614.0 - 1.0);
    // 9 V straight onto A0 is not clamped by the solver (no pin protection diodes): the ADC
    // clamps to 1023 itself (core/src/mcu/adc.rs).
    let mut c = build(
        &[("b1", "battery-9v", &[1, 3]), ("r1", "r1k", &[1, 2])],
        &[("GND", "r3"), ("A0", "r2")],
    );
    let mut pins = PinBus::new(70);
    c.update(&mut pins).unwrap();
    assert!(pins.read_analog(14).is_finite());
}

#[test]
fn power_supply_voltage_sweep() {
    let mut c = build(
        &[("ps", "power-supply", &[1, 2]), ("r1", "r1k", &[1, 2])],
        &[("GND", "r2")],
    );
    // Default dial 5 V: 5 * 1000 / 1000.05 at the terminal.
    let st = solve(&mut c);
    near(v(&c, &st, 1).unwrap(), 5.0 * 1000.0 / 1000.05, 1e-6);
    for (slider, volts) in [
        (0.0, 0.0),
        (0.25, 3.0),
        (0.5, 6.0),
        (0.75, 9.0),
        (1.0, 12.0),
    ] {
        c.set_input("ps", "voltage", slider).unwrap();
        let st = solve(&mut c);
        let want = volts * 1000.0 / 1000.05;
        assert!(
            (v(&c, &st, 1).unwrap() - want).abs() < 1e-6,
            "slider {slider}"
        );
        near(st.component_ma["r1"] + 1e-9, want + 1e-9, 1e-6);
        assert!(st.overloaded_sources.is_empty());
    }
    // Out of range and NaN inputs are coerced, never poison the solve.
    c.set_input("ps", "voltage", 7.0).unwrap();
    let st = solve(&mut c);
    near(v(&c, &st, 1).unwrap(), 12.0 * 1000.0 / 1000.05, 1e-6);
    c.set_input("ps", "voltage", f64::NAN).unwrap();
    let st = solve(&mut c);
    near(v(&c, &st, 1).unwrap(), 5.0 * 1000.0 / 1000.05, 1e-6);
}

#[test]
fn coin_cell_sags_under_load() {
    // 3 V behind 15 ohm into 100 ohm: 26.087 mA, terminal 2.6087 V.
    let mut c = build(
        &[
            ("b1", "battery-coin-cr2032", &[1, 2]),
            ("r1", "r100", &[1, 2]),
        ],
        &[],
    );
    let st = solve(&mut c);
    near(st.component_ma["r1"], 3.0 / 115.0 * 1e3, 1e-6);
    near(st.part_outputs["b1"]["volts"], 3.0 * 100.0 / 115.0, 1e-6);
}

#[test]
fn battery_validation_rejects_bad_values_and_unknown_keys() {
    let (_, lib) = board_lib();
    for (key, val) in [
        ("voltage_v", -1.0),
        ("voltage_v", f64::NAN),
        ("voltage_v", 1000.0),
        ("internal_resistance_ohm", 0.0),
        ("internal_resistance_ohm", -3.0),
    ] {
        let mut l = lib.clone();
        let mut b = l.get("battery-9v").unwrap().clone();
        b.behavior.set_f64(key, val);
        l.insert(b);
        assert!(
            try_build(l, &[("b1", "battery-9v", &[1, 2])], &[]).is_err(),
            "{key} = {val}"
        );
    }
    let mut l = lib.clone();
    let mut b = l.get("battery-9v").unwrap().clone();
    b.behavior.set_f64("capacity_mah", 500.0);
    l.insert(b);
    assert!(try_build(l, &[("b1", "battery-9v", &[1, 2])], &[]).is_err());
    let mut l = lib;
    let mut p = l.get("power-supply").unwrap().clone();
    p.behavior.set_f64("max_voltage_v", 0.0);
    l.insert(p);
    assert!(try_build(l, &[("p", "power-supply", &[1, 2])], &[]).is_err());
}
