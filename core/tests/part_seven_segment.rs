//! 7-segment parts through the full circuit stack on an Uno: single digit (common cathode and
//! anode) and the 4-digit multiplexed display. Known answers: 5 V - 220 ohm - segment (red, 2.0 V
//! knee, 1 ohm) = 3 / 221 = 13.575 mA; an Uno pin adds its 25 ohm output resistance.
use pinboard_core::board::Board;
use pinboard_core::circuit::component_loader::ComponentLibrary;
use pinboard_core::circuit::{
    BreadboardPreset, BreadboardSpec, Circuit, CircuitSpec, Hole, Node, PlacedComponent, Wire,
};
use pinboard_core::mcu::PinBus;

const SEGS: [&str; 8] = ["a", "b", "c", "d", "e", "f", "g", "dp"];

fn strip(c: char, r: u32) -> Node {
    Node::Hole {
        breadboard: 0,
        hole: Hole::strip(c, r),
    }
}
fn bp(n: &str) -> Node {
    Node::BoardPin(n.into())
}
fn near(a: f64, b: f64, rel: f64) {
    assert!((a - b).abs() <= rel * b.abs().max(1e-9), "{a} vs {b}");
}

/// The display `comp` sits in column b, one row (30, 31, ...) per pin. Each `(pin, board pin)` in
/// `wires` goes through its own 220 ohm resistor (column c, rows 1, 2, ...); each `(pin, board
/// pin)` in `direct` is wired straight to the pin's row.
fn rig(comp: &str, wires: &[(&str, &str)], direct: &[(&str, &str)]) -> Circuit {
    let root = env!("CARGO_MANIFEST_DIR");
    let board = Board::load(format!("{root}/../boards/uno/board.toml")).unwrap();
    let lib = ComponentLibrary::scan(format!("{root}/../components")).unwrap();
    let names: Vec<String> = lib
        .get(comp)
        .unwrap()
        .pins
        .iter()
        .map(|p| p.name.clone())
        .collect();
    let row = |pin: &str| 30 + names.iter().position(|n| n == pin).unwrap() as u32;
    let mut spec_wires = Vec::new();
    let mut components = vec![PlacedComponent {
        id: "d1".into(),
        component: comp.into(),
        holes: (0..names.len() as u32)
            .map(|i| (0, Hole::strip('b', 30 + i)))
            .collect(),
    }];
    for (i, (pin, src)) in wires.iter().enumerate() {
        let r = 1 + i as u32;
        spec_wires.push(Wire {
            a: bp(src),
            b: strip('a', r),
        });
        components.push(PlacedComponent {
            id: format!("r{r}"),
            component: "resistor".into(),
            holes: vec![(0, Hole::strip('c', r)), (0, Hole::strip('c', row(pin)))],
        });
    }
    for (pin, src) in direct {
        spec_wires.push(Wire {
            a: bp(src),
            b: strip('a', row(pin)),
        });
    }
    let spec = CircuitSpec {
        breadboards: vec![BreadboardSpec::new(0, BreadboardPreset::Full)],
        wires: spec_wires,
        components,
    };
    Circuit::build(&board, &lib, &spec).unwrap()
}

fn out(c: &Circuit, p: &PinBus, key: &str) -> f64 {
    c.solve(p).unwrap().part_outputs["d1"][key]
}

fn drive(p: &mut PinBus, pin: u8, high: bool) {
    p.set_mcu(pin, true, high, false);
}

const I_5V: f64 = 3.0 / 221.0 * 1e3; // mA, 5 V - 220 ohm - red segment
const B_5V: f64 = I_5V / 20.0;

#[test]
fn cathode_segment_current_at_5v_through_220() {
    let c = rig("seven-segment", &[("a", "5V")], &[("com1", "GND")]);
    let s = c.solve(&PinBus::new(70)).unwrap();
    near(s.component_ma["d1"], I_5V, 0.01); // first element is segment a
    near(s.part_outputs["d1"]["seg_a"], B_5V, 0.01);
    for k in ["b", "c", "d", "e", "f", "g", "dp"] {
        assert!(s.part_outputs["d1"][&format!("seg_{k}")] < 1e-6, "{k} lit");
    }
}

#[test]
fn second_common_pin_is_the_same_net() {
    let c = rig("seven-segment", &[("g", "5V")], &[("com2", "GND")]);
    near(
        c.solve(&PinBus::new(70)).unwrap().part_outputs["d1"]["seg_g"],
        B_5V,
        0.01,
    );
}

#[test]
fn mcu_shows_a_seven() {
    // Segments a, b, c on D2..D4 high; d..dp low. Uno pin: 25 ohm in series.
    let c = rig(
        "seven-segment",
        &[
            ("a", "D2"),
            ("b", "D3"),
            ("c", "D4"),
            ("d", "D5"),
            ("e", "D6"),
            ("f", "D7"),
            ("g", "D8"),
            ("dp", "D9"),
        ],
        &[("com1", "GND")],
    );
    let mut p = PinBus::new(70);
    for (i, _) in SEGS.iter().enumerate() {
        drive(&mut p, 2 + i as u8, i < 3);
    }
    let want = 3.0 / 246.0 * 1e3 / 20.0;
    for (i, k) in SEGS.iter().enumerate() {
        let b = out(&c, &p, &format!("seg_{k}"));
        if i < 3 {
            near(b, want, 0.01);
        } else {
            assert!(b < 1e-6, "{k} = {b}");
        }
    }
}

#[test]
fn common_anode_lights_when_the_pin_is_pulled_low() {
    let wiring = (&[("a", "GND")][..], &[("com1", "5V")][..]);
    let c = rig("seven-segment-anode", wiring.0, wiring.1);
    near(out(&c, &PinBus::new(70), "seg_a"), B_5V, 0.01);
    // The same wiring on a common-cathode part has every segment reverse biased.
    let c = rig("seven-segment", wiring.0, wiring.1);
    assert!(out(&c, &PinBus::new(70), "seg_a") < 1e-6);
    // An anode segment driven high (no voltage across it) stays dark.
    let c = rig("seven-segment-anode", &[("a", "5V")], &[("com1", "5V")]);
    assert!(out(&c, &PinBus::new(70), "seg_a") < 1e-6);
}

#[test]
fn four_digit_lights_only_the_selected_digit() {
    // Segments a, b through 220 ohm from D2, D3; digit commons straight on D10..D13.
    let c = rig(
        "seven-segment-4digit",
        &[("a", "D2"), ("b", "D3")],
        &[("d1", "D10"), ("d2", "D11"), ("d3", "D12"), ("d4", "D13")],
    );
    let mut p = PinBus::new(70);
    drive(&mut p, 2, true);
    drive(&mut p, 3, true);
    // Two lit segments share one 25 ohm common sink: 3 / (25 + 220 + 1 + 2 * 25).
    let want = 3.0 / 296.0 * 1e3 / 20.0;
    for sel in 0..4u8 {
        for d in 0..4u8 {
            drive(&mut p, 10 + d, d != sel); // selected digit low, the others high
        }
        for d in 0..4u8 {
            for k in SEGS {
                let b = out(&c, &p, &format!("d{}_{k}", d + 1));
                if d == sel && (k == "a" || k == "b") {
                    near(b, want, 0.01);
                } else {
                    assert!(b < 1e-6, "select {sel}: d{}_{k} = {b}", d + 1);
                }
            }
        }
    }
    // No digit selected (all commons high): nothing lights.
    for d in 0..4u8 {
        drive(&mut p, 10 + d, true);
    }
    assert!(out(&c, &p, "d1_a") < 1e-6);
}

#[test]
fn four_digit_brightness_matches_a_single_led() {
    // 5 V - 220 - segment a of digit 3 - GND on its common.
    let c = rig("seven-segment-4digit", &[("a", "5V")], &[("d3", "GND")]);
    near(out(&c, &PinBus::new(70), "d3_a"), B_5V, 0.01);
    assert!(out(&c, &PinBus::new(70), "d2_a") < 1e-6);
}

#[test]
fn bad_params_and_pins_are_rejected() {
    let root = env!("CARGO_MANIFEST_DIR");
    let lib = ComponentLibrary::scan(format!("{root}/../components")).unwrap();
    let mut c = lib.get("seven-segment").unwrap().clone();
    assert!(pinboard_core::circuit::part::parse(&c).is_ok());
    c.pins.pop();
    assert!(pinboard_core::circuit::part::parse(&c).is_err());
}
