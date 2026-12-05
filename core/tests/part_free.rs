//! Free-standing parts: a part with no breadboard holes (`PlacedComponent::holes` empty) has
//! standalone pin nodes and connects only through wires. Hand-computed answers from the TOML numbers
//! (battery-9v 9 V / 1.5 ohm, battery-2xaa 3 V / 0.3 ohm, power-supply 0.05 ohm output).
use pinboard_core::board::Board;
use pinboard_core::circuit::component_loader::ComponentLibrary;
use pinboard_core::circuit::{
    BreadboardPreset, BreadboardSpec, Circuit, CircuitSpec, Hole, Netlist, NetlistError, Node,
    PinRef, PlacedComponent, Wire,
};
use pinboard_core::mcu::PinBus;

fn lib() -> ComponentLibrary {
    let root = env!("CARGO_MANIFEST_DIR");
    let mut lib = ComponentLibrary::scan(format!("{root}/../components")).unwrap();
    let mut r = lib.get("resistor").unwrap().clone();
    r.component.name = "r470".into();
    r.behavior.set_f64("resistance_ohm", 470.0);
    lib.insert(r);
    let mut r = lib.get("resistor").unwrap().clone();
    r.component.name = "r100".into();
    r.behavior.set_f64("resistance_ohm", 100.0);
    lib.insert(r);
    let mut led = lib.get("led").unwrap().clone();
    led.component.name = "led2v".into();
    led.behavior.set_f64("forward_voltage_v", 2.0);
    lib.insert(led);
    lib
}
fn board() -> Board {
    Board::load(format!(
        "{}/../boards/uno/board.toml",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap()
}
fn row(r: u32) -> Node {
    Node::Hole {
        breadboard: 0,
        hole: Hole::strip('a', r),
    }
}
fn pin(c: &str, p: &str) -> Node {
    Node::Pin(PinRef::new(c, p))
}
fn wire(a: Node, b: Node) -> Wire {
    Wire { a, b }
}
/// (id, component, rows): rows empty = free-standing; else column b + index, one row per pin.
fn build(parts: &[(&str, &str, &[u32])], wires: Vec<Wire>) -> Circuit {
    let spec = CircuitSpec {
        breadboards: vec![BreadboardSpec::new(0, BreadboardPreset::Full)],
        wires,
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
    Circuit::build(&board(), &lib(), &spec).unwrap()
}
fn solve(c: &mut Circuit) -> pinboard_core::circuit::CircuitState {
    let mut pins = PinBus::new(70);
    c.update(&mut pins).unwrap();
    c.state().unwrap().clone()
}
fn near(a: f64, b: f64, rel: f64) {
    assert!((a - b).abs() <= rel * b.abs().max(1e-9), "{a} vs {b}");
}

#[test]
fn ground_battery_wired_to_a_breadboard_led_circuit() {
    // 9 V battery on the ground, plus wire to row 1, 470 ohm row 1-2, LED row 2-3, minus wire to row 3:
    // (9 - 2.0) / (1.5 + 470 + 1) = 14.8148 mA, identical to the same battery plugged into holes.
    let mut c = build(
        &[
            ("b1", "battery-9v", &[]),
            ("r1", "r470", &[1, 2]),
            ("d1", "led2v", &[2, 3]),
        ],
        vec![
            wire(pin("b1", "plus"), row(1)),
            wire(pin("b1", "minus"), row(3)),
        ],
    );
    let st = solve(&mut c);
    near(st.component_ma["d1"], 7.0 / 472.5 * 1e3, 1e-4);
    near(st.component_ma["b1"], 7.0 / 472.5 * 1e3, 1e-4);
    assert!(st.led_brightness["d1"] > 0.5);
    assert!(st.floating_nets.is_empty() && st.overloaded_sources.is_empty());
    let i = 7.0 / 472.5;
    near(
        c.voltage(&st, &pin("b1", "plus")).unwrap(),
        9.0 - i * 1.5,
        1e-6,
    );
    assert!(c.voltage(&st, &pin("b1", "minus")).unwrap().abs() < 1e-9);
}

#[test]
fn ground_part_matches_the_same_part_in_holes_bit_for_bit() {
    let run = |free: bool| {
        let (b, w): (&[u32], Vec<Wire>) = if free {
            (
                &[],
                vec![
                    wire(pin("b1", "plus"), row(1)),
                    wire(pin("b1", "minus"), row(3)),
                ],
            )
        } else {
            (&[1, 3], vec![])
        };
        let mut c = build(
            &[
                ("b1", "battery-9v", b),
                ("r1", "r470", &[1, 2]),
                ("d1", "led2v", &[2, 3]),
            ],
            w,
        );
        let st = solve(&mut c);
        (st.component_ma["d1"], st.component_ma["r1"])
    };
    let (a, b) = (run(true), run(false));
    assert_eq!(a.0.to_bits(), b.0.to_bits());
    assert_eq!(a.1.to_bits(), b.1.to_bits());
}

#[test]
fn free_part_without_wires_is_a_floating_island_and_never_nan() {
    let mut c = build(
        &[
            ("b1", "battery-9v", &[]),
            ("p1", "power-supply", &[]),
            ("r1", "r470", &[]),
        ],
        vec![],
    );
    let st = solve(&mut c);
    for (id, ma) in &st.component_ma {
        assert!(ma.is_finite(), "{id}: {ma}");
    }
    for v in st.net_voltages.iter().flatten() {
        assert!(v.is_finite());
    }
    for o in st.part_outputs.values().flat_map(|o| o.values()) {
        assert!(o.is_finite());
    }
    assert!(
        st.component_ma["b1"].abs() < 1e-6 && st.component_ma["r1"].abs() < 1e-6,
        "{:?}",
        st.component_ma
    );
}

#[test]
fn two_free_batteries_wired_in_series_add_up() {
    // 9 V (1.5 ohm) + 3 V (0.3 ohm) in series into 100 ohm on the breadboard: 12 / 101.8 A.
    let mut c = build(
        &[
            ("a", "battery-9v", &[]),
            ("b", "battery-2xaa", &[]),
            ("r1", "r100", &[1, 2]),
        ],
        vec![
            wire(pin("a", "minus"), pin("b", "plus")),
            wire(pin("a", "plus"), row(1)),
            wire(pin("b", "minus"), row(2)),
        ],
    );
    let st = solve(&mut c);
    near(st.component_ma["r1"], 12.0 / 101.8 * 1e3, 1e-6);
    near(st.component_ma["a"], st.component_ma["b"], 1e-9);
}

#[test]
fn free_supply_minus_to_board_gnd_powers_a_resistor() {
    let mut c = build(
        &[("p1", "power-supply", &[]), ("r1", "r100", &[1, 2])],
        vec![
            wire(pin("p1", "plus"), row(1)),
            wire(pin("p1", "minus"), row(2)),
            wire(Node::BoardPin("GND".into()), row(2)),
        ],
    );
    let st = solve(&mut c);
    // Default setting of the supply: whatever it is, I = V / (100 + 0.05) with V from its output.
    let v = st.part_outputs["p1"]["volts"];
    assert!(v > 0.0);
    near(st.component_ma["r1"], v / 100.0 * 1e3, 1e-3);
}

#[test]
fn duplicate_free_pin_is_an_error() {
    let mut n = Netlist::new();
    n.add_free_pin(PinRef::new("b1", "plus")).unwrap();
    assert!(matches!(
        n.add_free_pin(PinRef::new("b1", "plus")),
        Err(NetlistError::PinAlreadyPlaced(_))
    ));
}
