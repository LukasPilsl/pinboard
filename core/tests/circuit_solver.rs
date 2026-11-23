use pinboard_core::board::Board;
use pinboard_core::circuit::component_loader::ComponentLibrary;
use pinboard_core::circuit::solver::{solve, Element, SolveError, SolverOptions};
use pinboard_core::circuit::{
    BreadboardPreset, BreadboardSpec, Circuit, CircuitError, CircuitSpec, Hole, Node,
    PlacedComponent, Wire,
};
use pinboard_core::mcu::PinBus;

fn opts() -> SolverOptions {
    SolverOptions::default()
}

fn near(a: f64, b: f64, rel: f64) {
    assert!((a - b).abs() <= rel * b.abs().max(1e-9), "{a} vs {b}");
}

fn res(a: usize, b: usize, ohm: f64) -> Element {
    Element::Resistor { a, b, ohm }
}

#[test]
fn led_series_resistor() {
    // node 0 = 5 V, 1 = mid, 2 = GND
    let els = [
        res(0, 1, 220.0),
        Element::Led {
            anode: 1,
            cathode: 2,
            vf: 2.0,
            rs: 1.0,
        },
    ];
    let s = solve(3, &[(0, 5.0), (2, 0.0)], &els, &opts()).unwrap();
    near(s.currents[1] * 1e3, 3.0 / 221.0 * 1e3, 0.01);
}

#[test]
fn divider() {
    let els = [res(0, 1, 10e3), res(1, 2, 10e3)];
    let s = solve(3, &[(0, 5.0), (2, 0.0)], &els, &opts()).unwrap();
    near(s.voltages[1], 2.5, 1e-6);
}

#[test]
fn reversed_led_is_off() {
    let els = [
        res(0, 1, 220.0),
        Element::Led {
            anode: 2,
            cathode: 1,
            vf: 2.0,
            rs: 1.0,
        },
    ];
    let s = solve(3, &[(0, 5.0), (2, 0.0)], &els, &opts()).unwrap();
    assert!(s.currents[1].abs() < 1e-9);
}

#[test]
fn floating_subnet_is_finite() {
    let els = [res(0, 1, 1e3)];
    let s = solve(2, &[], &els, &opts()).unwrap();
    assert!(s.voltages.iter().all(|v| v.is_finite()));
    assert!(s.floating.iter().all(|&f| f));
}

#[test]
fn non_convergence_is_an_error() {
    let els = [Element::Unstable { a: 0, b: 1 }];
    let r = solve(2, &[(0, 5.0)], &els, &opts());
    assert!(matches!(r, Err(SolveError::NoConvergence { .. })));
}

#[test]
fn bad_inputs_never_panic() {
    for ohm in [f64::NAN, f64::INFINITY, -1.0, 0.0] {
        assert!(solve(2, &[(0, 1.0)], &[res(0, 1, ohm)], &opts()).is_err());
    }
    assert!(solve(2, &[], &[res(0, 5, 1.0)], &opts()).is_err());
    assert!(solve(2, &[(0, f64::NAN)], &[], &opts()).is_err());
    assert!(solve(2, &[(0, 1.0), (0, 2.0)], &[], &opts()).is_err());
    assert!(matches!(
        solve(300, &[], &[], &opts()),
        Err(SolveError::TooManyNets { .. })
    ));
    let els = [res(0, 1, 1e-300), res(1, 2, 1e300)];
    let _ = solve(3, &[(0, 1e300), (2, -1e300)], &els, &opts());
}

fn board() -> Board {
    Board::load(format!(
        "{}/../boards/uno/board.toml",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap()
}

fn lib() -> ComponentLibrary {
    ComponentLibrary::scan(format!("{}/../components", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

fn strip(c: char, r: u32) -> Node {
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

/// D13 -> LED -> 220 ohm -> GND.
fn led_circuit(reversed: bool) -> Circuit {
    let leds = if reversed {
        [('b', 11), ('b', 10)]
    } else {
        [('b', 10), ('b', 11)]
    };
    let spec = CircuitSpec {
        breadboards: vec![BreadboardSpec::new(0, BreadboardPreset::Full)],
        wires: vec![
            wire(bp("D13"), strip('a', 10)),
            wire(bp("GND"), strip('a', 14)),
        ],
        components: vec![
            part("led1", "led", &leds),
            part("r1", "resistor", &[('c', 11), ('c', 14)]),
        ],
    };
    Circuit::build(&board(), &lib(), &spec).unwrap()
}

fn pins() -> PinBus {
    PinBus::new(70)
}

#[test]
fn mcu_pin_drives_led() {
    let mut c = led_circuit(false);
    let mut p = pins();
    p.set_mcu(13, true, true, false);
    let s = c.solve(&p).unwrap();
    near(s.component_ma["led1"], 3.0 / 246.0 * 1e3, 0.01);
    near(s.led_brightness["led1"], 0.61, 0.02);
    assert!(s.overcurrent.is_empty());
    p.set_mcu(13, true, false, false);
    assert!(c.solve(&p).unwrap().component_ma["led1"].abs() < 1e-6);
    assert!(c.update(&mut p).unwrap());
    assert!(!c.update(&mut p).unwrap(), "no change, no solve");
}

#[test]
fn reversed_led_off_in_circuit() {
    let c = led_circuit(true);
    let mut p = pins();
    p.set_mcu(13, true, true, false);
    let s = c.solve(&p).unwrap();
    assert!(s.component_ma["led1"].abs() < 1e-6);
    assert!(s.led_brightness["led1"] < 1e-3);
}

#[test]
fn pullup_button() {
    let spec = CircuitSpec {
        breadboards: vec![BreadboardSpec::new(0, BreadboardPreset::Full)],
        wires: vec![
            wire(bp("D2"), strip('a', 10)),
            wire(bp("GND"), strip('a', 12)),
        ],
        components: vec![part(
            "btn",
            "pushbutton",
            &[('b', 10), ('c', 11), ('b', 12), ('c', 13)],
        )],
    };
    let mut c = Circuit::build(&board(), &lib(), &spec).unwrap();
    let mut p = pins();
    p.set_mcu(2, false, true, true);
    c.update(&mut p).unwrap();
    assert!(p.read_pin(2), "unpressed reads high");
    c.set_pressed("btn", true).unwrap();
    assert!(c.update(&mut p).unwrap());
    assert!(!p.read_pin(2), "pressed reads low");
    let v = c.voltage(c.state().unwrap(), &bp("D2")).unwrap();
    assert!(v < 0.01, "{v}");
    c.set_pressed("btn", false).unwrap();
    c.update(&mut p).unwrap();
    assert!(p.read_pin(2));
    assert!(matches!(
        c.set_pressed("nope", true),
        Err(CircuitError::UnknownInstance(_))
    ));
}

#[test]
fn rail_short_is_rejected() {
    let spec = CircuitSpec {
        breadboards: vec![BreadboardSpec::new(0, BreadboardPreset::Full)],
        wires: vec![
            wire(bp("5V"), strip('a', 1)),
            wire(bp("GND"), strip('b', 1)),
        ],
        components: vec![],
    };
    assert!(matches!(
        Circuit::build(&board(), &lib(), &spec),
        Err(CircuitError::ShortCircuit { .. })
    ));
    // Through a jumper component too.
    let spec = CircuitSpec {
        breadboards: vec![BreadboardSpec::new(0, BreadboardPreset::Full)],
        wires: vec![
            wire(bp("5V"), strip('a', 1)),
            wire(bp("GND"), strip('a', 2)),
        ],
        components: vec![part("j", "jumper", &[('b', 1), ('b', 2)])],
    };
    assert!(Circuit::build(&board(), &lib(), &spec).is_err());
}

#[test]
fn build_errors() {
    let mut spec = CircuitSpec {
        breadboards: vec![BreadboardSpec::new(0, BreadboardPreset::Full)],
        wires: vec![],
        components: vec![part("x", "nothing", &[('a', 1)])],
    };
    assert!(matches!(
        Circuit::build(&board(), &lib(), &spec),
        Err(CircuitError::UnknownComponent(_))
    ));
    spec.components = vec![
        part("r", "resistor", &[('a', 1), ('a', 3)]),
        part("r", "resistor", &[('a', 5), ('a', 7)]),
    ];
    assert!(matches!(
        Circuit::build(&board(), &lib(), &spec),
        Err(CircuitError::DuplicateId(_))
    ));
    spec.components = vec![part("r", "resistor", &[('a', 1)])];
    assert!(Circuit::build(&board(), &lib(), &spec).is_err());
}
