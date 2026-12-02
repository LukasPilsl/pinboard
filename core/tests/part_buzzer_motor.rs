//! buzzer-active and dc-motor through the full circuit stack on an Uno (known answers from
//! docs/component-catalog.md section 5, recomputed for the shipped numbers: buzzer 150 ohm and
//! sounding from 2 V; motor 20 ohm, speed = V / 6 V).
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

fn out(c: &mut Circuit, id: &str, key: &str) -> f64 {
    let mut pins = PinBus::new(70);
    c.update(&mut pins).unwrap();
    c.state().unwrap().part_outputs[id][key]
}

#[test]
fn buzzer_at_5v_draws_33ma_and_sounds() {
    let mut c = build(
        &[("z1", "buzzer-active", &[1, 2])],
        &[("5V", 1), ("GND", 2)],
    );
    near(ma(&mut c, "z1"), 5.0 / 150.0 * 1e3, 1e-3);
    assert_eq!(out(&mut c, "z1", "sounding"), 1.0);
}

#[test]
fn buzzer_reversed_is_silent() {
    let mut c = build(
        &[("z1", "buzzer-active", &[2, 1])],
        &[("5V", 1), ("GND", 2)],
    );
    assert_eq!(out(&mut c, "z1", "sounding"), 0.0);
}

#[test]
fn buzzer_loads_a_divider_and_needs_2v() {
    // 5 V - 220 - buzzer 150 - GND: 5 * 150 / 370 = 2.027 V, I = 13.51 mA, still sounding.
    let mut c = build(
        &[
            ("r1", "resistor", &[1, 2]),
            ("z1", "buzzer-active", &[2, 3]),
        ],
        &[("5V", 1), ("GND", 3)],
    );
    near(volts(&mut c, 2), 5.0 * 150.0 / 370.0, 1e-3);
    near(ma(&mut c, "z1"), 5.0 / 370.0 * 1e3, 1e-3);
    assert_eq!(out(&mut c, "z1", "sounding"), 1.0);
    // 5 V - 220 - 220 - buzzer: 5 * 150 / 590 = 1.271 V, below 2 V: silent.
    let mut c = build(
        &[
            ("r1", "resistor", &[1, 2]),
            ("r2", "resistor", &[2, 3]),
            ("z1", "buzzer-active", &[3, 4]),
        ],
        &[("5V", 1), ("GND", 4)],
    );
    near(volts(&mut c, 3), 5.0 * 150.0 / 590.0, 1e-3);
    assert_eq!(out(&mut c, "z1", "sounding"), 0.0);
}

#[test]
fn motor_at_5v_draws_250ma_and_speed_follows_voltage() {
    let mut c = build(&[("m1", "dc-motor", &[1, 2])], &[("5V", 1), ("GND", 2)]);
    near(ma(&mut c, "m1"), 250.0, 1e-3);
    near(out(&mut c, "m1", "speed"), 5.0 / 6.0, 1e-3);
    near(out(&mut c, "m1", "rpm"), 5.0 / 6.0 * 10_000.0, 1e-3);
    // Reversed polarity spins the other way.
    let mut c = build(&[("m1", "dc-motor", &[2, 1])], &[("5V", 1), ("GND", 2)]);
    near(out(&mut c, "m1", "speed"), -5.0 / 6.0, 1e-3);
}

#[test]
fn motor_in_divider_runs_slower() {
    // 5 V - 220 - motor 20 - GND: V = 5 * 20 / 240 = 0.4167 V, speed 0.0694.
    let mut c = build(
        &[("r1", "resistor", &[1, 2]), ("m1", "dc-motor", &[2, 3])],
        &[("5V", 1), ("GND", 3)],
    );
    near(out(&mut c, "m1", "speed"), 5.0 * 20.0 / 240.0 / 6.0, 1e-3);
}

fn drive(c: &mut Circuit, level: bool) -> Vec<String> {
    let mut pins = PinBus::new(70);
    pins.set_mcu(13, true, level, false);
    c.solve(&pins).unwrap().overcurrent
}

#[test]
fn motor_direct_from_a_pin_is_overcurrent() {
    // D13 (25 ohm) into 20 ohm: 5 / 45 = 111 mA > 40 mA.
    let mut c = build(&[("m1", "dc-motor", &[1, 2])], &[("D13", 1), ("GND", 2)]);
    assert_eq!(drive(&mut c, true), vec!["D13".to_string()]);
    let mut pins = PinBus::new(70);
    pins.set_mcu(13, true, true, false);
    near(
        c.solve(&pins).unwrap().component_ma["m1"],
        5.0 / 45.0 * 1e3,
        1e-3,
    );
    assert!(drive(&mut c, false).is_empty());
}

#[test]
fn buzzers_on_a_pin_flag_only_when_over_40ma() {
    // One buzzer: 5 / 175 = 28.6 mA, within the pin limit. Two in parallel: 5 / 100 = 50 mA.
    let mut c = build(
        &[("z1", "buzzer-active", &[1, 2])],
        &[("D13", 1), ("GND", 2)],
    );
    assert!(drive(&mut c, true).is_empty());
    let mut c = build(
        &[
            ("z1", "buzzer-active", &[1, 2]),
            ("z2", "buzzer-active", &[1, 2]),
        ],
        &[("D13", 1), ("GND", 2)],
    );
    assert_eq!(drive(&mut c, true), vec!["D13".to_string()]);
}

/// The part model parsed from the shipped component file, for checks at exact voltages that a
/// resistor divider cannot hit with the shipped 220 ohm and 150 ohm values.
fn model(name: &str) -> Box<dyn pinboard_core::circuit::part::PartModel> {
    let root = env!("CARGO_MANIFEST_DIR");
    let lib = ComponentLibrary::scan(format!("{root}/../components")).unwrap();
    pinboard_core::circuit::part::parse(lib.get(name).unwrap()).unwrap()
}

/// Outputs of a two-pin part whose pins sit at `va` (pin 0) and `vb` (pin 1) volts.
fn two_pin_outputs(name: &str, va: f64, vb: f64) -> pinboard_core::circuit::part::Outputs {
    use pinboard_core::circuit::Solution;
    let sol = Solution {
        voltages: vec![va, vb],
        currents: vec![],
        floating: vec![false, false],
        iterations: 0,
    };
    let mut out = Default::default();
    model(name).outputs(0.0, &[0, 1], &sol, &mut out);
    out
}

#[test]
fn buzzer_sounds_at_exactly_2v() {
    // Threshold is v >= 2.00 V: exactly 2.00 sounds, 1.99 is silent.
    assert_eq!(two_pin_outputs("buzzer-active", 2.0, 0.0)["sounding"], 1.0);
    assert_eq!(two_pin_outputs("buzzer-active", 1.99, 0.0)["sounding"], 0.0);
}

#[test]
fn motor_speed_clamps_at_full_scale_and_reverses() {
    // speed = V / 6 V, clamped to -1..=1: 12 V gives 1.0, -5 V gives -5/6 = -0.8333.
    near(two_pin_outputs("dc-motor", 12.0, 0.0)["speed"], 1.0, 1e-12);
    near(
        two_pin_outputs("dc-motor", 0.0, 5.0)["speed"],
        -5.0 / 6.0,
        1e-9,
    );
}
