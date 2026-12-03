//! Node voltages for the UI's multimeter: `Circuit::voltage` on holes, board pins and part pins.
use pinboard_core::board::Board;
use pinboard_core::circuit::component_loader::ComponentLibrary;
use pinboard_core::circuit::{
    BreadboardPreset, BreadboardSpec, Circuit, CircuitSpec, Hole, Node, PinRef, PlacedComponent,
    Wire,
};
use pinboard_core::mcu::PinBus;

fn hole(c: char, r: u32) -> Node {
    Node::Hole {
        breadboard: 0,
        hole: Hole::strip(c, r),
    }
}
fn bp(n: &str) -> Node {
    Node::BoardPin(n.into())
}
fn wire(a: Node, b: Node) -> Wire {
    Wire { a, b }
}
fn part(id: &str, comp: &str, holes: &[(char, u32)]) -> PlacedComponent {
    PlacedComponent {
        id: id.into(),
        component: comp.into(),
        holes: holes.iter().map(|&(c, r)| (0, Hole::strip(c, r))).collect(),
    }
}

/// Builds, solves once (no MCU) and returns a voltage lookup.
fn solved(spec: CircuitSpec) -> impl Fn(&Node) -> Option<f64> {
    let root = env!("CARGO_MANIFEST_DIR");
    let board = Board::load(format!("{root}/../boards/uno/board.toml")).unwrap();
    let lib = ComponentLibrary::scan(format!("{root}/../components")).unwrap();
    let mut c = Circuit::build(&board, &lib, &spec).unwrap();
    let mut pins = PinBus::new(70);
    c.update(&mut pins).unwrap();
    move |n| c.voltage(c.state().unwrap(), n)
}

fn near(v: Option<f64>, want: f64) {
    let v = v.expect("net should be solved");
    assert!((v - want).abs() < 1e-3, "{v} V, want {want} V");
}

fn base(wires: Vec<Wire>, components: Vec<PlacedComponent>) -> CircuitSpec {
    CircuitSpec {
        breadboards: vec![BreadboardSpec::new(0, BreadboardPreset::Full)],
        wires,
        components,
    }
}

#[test]
fn divider_mid_node_is_half_the_supply() {
    // 5V -> r1 -> mid -> r2 -> GND, both parts at the default (equal) resistance.
    let v = solved(base(
        vec![
            wire(bp("5V"), hole('a', 10)),
            wire(bp("GND"), hole('a', 16)),
        ],
        vec![
            part("r1", "resistor", &[('c', 10), ('c', 13)]),
            part("r2", "resistor", &[('d', 13), ('d', 16)]),
        ],
    ));
    near(v(&bp("5V")), 5.0);
    near(v(&bp("GND")), 0.0);
    near(v(&hole('a', 10)), 5.0);
    near(v(&hole('a', 13)), 2.5);
    // A part pin reads the net it sits on.
    near(v(&Node::Pin(PinRef::new("r1", "b"))), 2.5);
}

#[test]
fn led_resistor_node_voltages_are_consistent() {
    // 5V -> 220 ohm -> LED -> GND.
    let v = solved(base(
        vec![
            wire(bp("5V"), hole('a', 10)),
            wire(bp("GND"), hole('a', 14)),
        ],
        vec![
            part("r1", "resistor", &[('c', 10), ('c', 13)]),
            part("led1", "led", &[('b', 13), ('b', 14)]),
        ],
    ));
    let mid = v(&hole('a', 13)).unwrap();
    assert!(
        mid > 1.0 && mid < 3.0,
        "LED forward voltage region, got {mid}"
    );
    near(v(&hole('a', 10)), 5.0);
    near(v(&hole('a', 14)), 0.0);
}

#[test]
fn holes_of_one_strip_report_equal_voltage() {
    let v = solved(base(
        vec![
            wire(bp("5V"), hole('a', 10)),
            wire(bp("GND"), hole('a', 16)),
        ],
        vec![
            part("r1", "resistor", &[('c', 10), ('c', 13)]),
            part("r2", "resistor", &[('d', 13), ('d', 16)]),
        ],
    ));
    let strip: Vec<_> = ['a', 'b', 'c', 'd', 'e'].map(|c| v(&hole(c, 13))).to_vec();
    assert!(strip.iter().all(|x| *x == strip[0]), "{strip:?}");
    // The f..j half is a different strip: it is not connected, so it is open.
    assert_eq!(v(&hole('f', 13)), None);
}

#[test]
fn floating_and_unknown_nets_read_open() {
    // r1 hangs between two strips with no source: floating. Strip 40 touches nothing.
    let v = solved(base(
        vec![],
        vec![part("r1", "resistor", &[('c', 20), ('c', 23)])],
    ));
    assert_eq!(v(&hole('a', 20)), None);
    assert_eq!(v(&hole('a', 40)), None);
    assert_eq!(
        v(&Node::Hole {
            breadboard: 9,
            hole: Hole::strip('a', 1)
        }),
        None
    );
    assert_eq!(v(&bp("NOPE")), None);
}
