//! rgb-led (common cathode and anode) and led-bar through the full circuit stack on an Uno.
//! Known answers (docs/component-catalog.md section 5): 5 V - 220 ohm - LED, junction `rs` 1 ohm,
//! so I = (5 - vf) / 221 and brightness = I / 20 mA.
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

fn h(col: char, row: u32) -> Node {
    Node::Hole {
        breadboard: 0,
        hole: Hole::strip(col, row),
    }
}

fn pin(name: &str) -> Node {
    Node::BoardPin(name.into())
}

fn placed(id: &str, comp: &str, holes: &[(char, u32)]) -> PlacedComponent {
    PlacedComponent {
        id: id.into(),
        component: comp.into(),
        holes: holes.iter().map(|&(c, r)| (0, Hole::strip(c, r))).collect(),
    }
}

fn build(components: Vec<PlacedComponent>, wires: Vec<(Node, Node)>) -> Circuit {
    let (board, lib) = board_lib();
    let spec = CircuitSpec {
        breadboards: vec![BreadboardSpec::new(0, BreadboardPreset::Full)],
        wires: wires.into_iter().map(|(a, b)| Wire { a, b }).collect(),
        components,
    };
    Circuit::build(&board, &lib, &spec).unwrap()
}

fn near(a: f64, b: f64, tol: f64) {
    assert!((a - b).abs() <= tol, "{a} vs {b}");
}

/// RGB LED on rows 11..14 (r, common, g, b), one 220 ohm resistor per colour pin.
/// The resistors' far ends are rows 10 (r), 15 (g) and 16 (b); the common is row 12.
fn rgb_parts(comp: &str) -> Vec<PlacedComponent> {
    vec![
        placed("rgb1", comp, &[('d', 11), ('d', 12), ('d', 13), ('d', 14)]),
        placed("rr", "resistor", &[('b', 10), ('b', 11)]),
        placed("rg", "resistor", &[('c', 13), ('c', 15)]),
        placed("rb", "resistor", &[('b', 14), ('b', 16)]),
    ]
}

fn outputs(
    c: &mut Circuit,
    pins: &mut PinBus,
    id: &str,
) -> std::collections::BTreeMap<String, f64> {
    c.update(pins).unwrap();
    c.state().unwrap().part_outputs[id].clone()
}

const RED_MA: f64 = (5.0 - 2.0) / 221.0 * 1e3;
const GB_MA: f64 = (5.0 - 3.0) / 221.0 * 1e3;

#[test]
fn rgb_common_cathode_per_channel_known_answers() {
    // 5 V on all three resistors, common to GND.
    let mut c = build(
        rgb_parts("rgb-led"),
        vec![
            (pin("5V"), h('a', 10)),
            (pin("5V"), h('a', 15)),
            (pin("5V"), h('a', 16)),
            (pin("GND"), h('a', 12)),
        ],
    );
    let o = outputs(&mut c, &mut PinBus::new(70), "rgb1");
    near(o["brightness_r"], RED_MA / 20.0, 1e-3);
    near(o["brightness_g"], GB_MA / 20.0, 1e-3);
    near(o["brightness_b"], GB_MA / 20.0, 1e-3);
    near(o["brightness"], RED_MA / 20.0, 1e-3);
    // The reported part current is the first junction (red).
    near(c.state().unwrap().component_ma["rgb1"], RED_MA, 0.01);
}

#[test]
fn rgb_mixing_channels_are_independent() {
    // Only red and blue powered: magenta mix, green dark.
    let mut c = build(
        rgb_parts("rgb-led"),
        vec![
            (pin("5V"), h('a', 10)),
            (pin("5V"), h('a', 16)),
            (pin("GND"), h('a', 12)),
        ],
    );
    let o = outputs(&mut c, &mut PinBus::new(70), "rgb1");
    near(o["brightness_r"], RED_MA / 20.0, 1e-3);
    assert!(
        o["brightness_g"] < 1e-6,
        "green leaked: {}",
        o["brightness_g"]
    );
    near(o["brightness_b"], GB_MA / 20.0, 1e-3);
}

#[test]
fn rgb_common_anode_lights_when_pulled_low() {
    // Common to 5 V, colour pins to GND through the resistors: same currents as the cathode part.
    let mut c = build(
        rgb_parts("rgb-led-common-anode"),
        vec![
            (pin("5V"), h('a', 12)),
            (pin("GND"), h('a', 10)),
            (pin("GND"), h('a', 15)),
        ],
    );
    // Blue's resistor end (row 16) floats: blue stays dark.
    let o = outputs(&mut c, &mut PinBus::new(70), "rgb1");
    near(o["brightness_r"], RED_MA / 20.0, 1e-3);
    near(o["brightness_g"], GB_MA / 20.0, 1e-3);
    assert!(o["brightness_b"] < 1e-6);
}

#[test]
fn rgb_common_cathode_ignores_reverse_polarity() {
    // Common to 5 V on a common-cathode part: nothing lights.
    let mut c = build(
        rgb_parts("rgb-led"),
        vec![
            (pin("5V"), h('a', 12)),
            (pin("GND"), h('a', 10)),
            (pin("GND"), h('a', 15)),
            (pin("GND"), h('a', 16)),
        ],
    );
    let o = outputs(&mut c, &mut PinBus::new(70), "rgb1");
    assert!(o["brightness"] < 1e-6);
}

#[test]
fn rgb_driven_from_mcu_pins() {
    // D9 -> red, D10 -> green, D11 -> blue; common cathode to GND.
    let mut c = build(
        rgb_parts("rgb-led"),
        vec![
            (pin("D9"), h('a', 10)),
            (pin("D10"), h('a', 15)),
            (pin("D11"), h('a', 16)),
            (pin("GND"), h('a', 12)),
        ],
    );
    let mut pins = PinBus::new(70);
    for (p, hi) in [(9, true), (10, false), (11, true)] {
        pins.set_mcu(p, true, hi, false);
    }
    let o = outputs(&mut c, &mut pins, "rgb1");
    assert!(o["brightness_r"] > 0.55 && o["brightness_r"] < 0.7, "{o:?}");
    assert!(o["brightness_g"] < 1e-6);
    assert!(
        o["brightness_b"] > 0.35 && o["brightness_b"] < 0.46,
        "{o:?}"
    );
    // Flip: green on only.
    for (p, hi) in [(9, false), (10, true), (11, false)] {
        pins.set_mcu(p, true, hi, false);
    }
    let o = outputs(&mut c, &mut pins, "rgb1");
    assert!(o["brightness_r"] < 1e-6 && o["brightness_b"] < 1e-6);
    assert!(o["brightness_g"] > 0.35, "{o:?}");
}

// ---- led-bar -------------------------------------------------------------------------------

const GREEN_MA: f64 = (5.0 - 2.2) / 221.0 * 1e3;

/// Bar straddling the centre channel: anodes a1..a10 at (e, 1..10), cathodes k1..k10 at
/// (f, 1..10). A 220 ohm resistor per segment links anode row n to feed row 20+n; every
/// cathode row goes to GND. `feed(n)` gives the wire source of feed row 20+n.
fn bar_circuit(feed: impl Fn(u32) -> Option<Node>) -> Circuit {
    let mut parts = vec![placed(
        "bar1",
        "led-bar",
        &(1..=10)
            .map(|n| ('e', n))
            .chain((1..=10).map(|n| ('f', n)))
            .collect::<Vec<_>>(),
    )];
    let mut wires = Vec::new();
    for n in 1..=10 {
        parts.push(placed(
            &format!("r{n}"),
            "resistor",
            &[('c', n), ('c', 20 + n)],
        ));
        wires.push((pin("GND"), h('g', n)));
        if let Some(src) = feed(n) {
            wires.push((src, h('a', 20 + n)));
        }
    }
    build(parts, wires)
}

#[test]
fn led_bar_segments_light_independently() {
    let lit = [1u32, 2, 5, 10];
    let mut c = bar_circuit(|n| lit.contains(&n).then(|| pin("5V")));
    let o = outputs(&mut c, &mut PinBus::new(70), "bar1");
    for n in 1..=10u32 {
        let b = o[&format!("brightness_{n}")];
        if lit.contains(&n) {
            near(b, GREEN_MA / 20.0, 1e-3);
        } else {
            assert!(b < 1e-6, "segment {n} leaked: {b}");
        }
    }
    near(o["brightness"], GREEN_MA / 20.0, 1e-3);
    // Same current as the single `led` oracle for green: component_ma is segment 1.
    near(c.state().unwrap().component_ma["bar1"], GREEN_MA, 0.01);
}

#[test]
fn led_bar_driven_as_level_meter_from_mcu() {
    // D2..D11 drive segments 1..10; level 6 lights the first six.
    let mut c = bar_circuit(|n| Some(pin(&format!("D{}", n + 1))));
    let mut pins = PinBus::new(70);
    for p in 2..=11u8 {
        pins.set_mcu(p, true, p - 1 <= 6, false);
    }
    let o = outputs(&mut c, &mut pins, "bar1");
    for n in 1..=10u32 {
        let b = o[&format!("brightness_{n}")];
        if n <= 6 {
            assert!(b > 0.5, "segment {n} dark: {b}");
        } else {
            assert!(b < 1e-6, "segment {n} lit: {b}");
        }
    }
}
