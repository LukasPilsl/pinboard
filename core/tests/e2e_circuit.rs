//! Phase 3 end-to-end: real blink firmware drives an LED through a 220 ohm resistor on a breadboard.
use pinboard_core::board::Board;
use pinboard_core::circuit::component_loader::ComponentLibrary;
use pinboard_core::circuit::GridPos;
use pinboard_core::circuit::{
    BreadboardPreset, BreadboardSpec, Circuit, CircuitSpec, Hole, Node, PlacedComponent, Polarity,
    RailSide, Wire,
};
use pinboard_core::mcu::assemble::{mcu_for_board, McuOptions};

fn board(name: &str) -> Board {
    let p = format!("{}/../boards/{name}/board.toml", env!("CARGO_MANIFEST_DIR"));
    Board::load(p).unwrap()
}

fn lib() -> ComponentLibrary {
    ComponentLibrary::scan(format!("{}/../components", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

fn spec() -> CircuitSpec {
    let h = |c, r| Node::Hole {
        breadboard: 0,
        hole: Hole::strip(c, r),
    };
    let rail = |i| Node::Hole {
        breadboard: 0,
        hole: Hole::rail(RailSide::Bottom, Polarity::Minus, i),
    };
    CircuitSpec {
        breadboards: vec![BreadboardSpec::new(0, BreadboardPreset::Full)],
        wires: vec![
            Wire {
                a: Node::BoardPin("D13".into()),
                b: h('a', 10),
            },
            Wire {
                a: Node::BoardPin("GND".into()),
                b: rail(0),
            },
            Wire {
                a: h('a', 14),
                b: rail(3),
            },
        ],
        components: vec![
            PlacedComponent {
                id: "led1".into(),
                component: "led".into(),
                holes: vec![(0, Hole::strip('b', 10)), (0, Hole::strip('b', 11))],
            },
            PlacedComponent {
                id: "r1".into(),
                component: "resistor".into(),
                holes: vec![(0, Hole::strip('c', 11)), (0, Hole::strip('c', 14))],
            },
        ],
    }
}

fn run(name: &str, hex: &str) {
    run_spec(name, hex, &spec());
}

fn run_spec(name: &str, hex: &str, spec: &CircuitSpec) {
    let b = board(name);
    let mut circuit = Circuit::build(&b, &lib(), spec).unwrap();
    let (mut mcu, _h) = mcu_for_board(&b, McuOptions::default()).unwrap();
    mcu.load_hex(hex).unwrap();
    let mut samples: Vec<(u64, bool, f64)> = Vec::new();
    let mut solves = 0;
    while mcu.cpu.cycles < 160_000 {
        mcu.step().unwrap();
        let ev = mcu.with_pins(|p| p.drain_events());
        for e in ev.iter().filter(|e| e.pin == 13) {
            if circuit.update_mcu(&mcu).unwrap() {
                solves += 1;
            }
            let br = circuit.state().unwrap().led_brightness["led1"];
            samples.push((mcu.cpu.cycles, e.driven == Some(true), br));
        }
    }
    assert!(samples.len() >= 8, "{name}: {} pin events", samples.len());
    for &(_, high, br) in &samples {
        if high {
            assert!(br > 0.5, "{name}: LED dim while high: {br}");
        } else {
            assert!(br < 0.01, "{name}: LED lit while low: {br}");
        }
    }
    for w in samples.windows(2).skip(1) {
        let d = (w[1].0 - w[0].0) as f64;
        assert!((15_200.0..=16_800.0).contains(&d), "{name}: interval {d}");
    }
    assert!(solves <= samples.len() + 2, "solved {solves} times");
}

#[test]
fn led_blinks_on_uno() {
    run("uno", include_str!("../../firmware/out/blink_uno.hex"));
}

#[test]
fn led_blinks_on_mega() {
    run(
        "mega2560",
        include_str!("../../firmware/out/blink_mega2560.hex"),
    );
}

/// Same blink circuit on a SECOND breadboard (bb0 stays empty), reached with jumper wires.
fn spec_second_breadboard() -> CircuitSpec {
    let h = |c, r| Node::Hole {
        breadboard: 1,
        hole: Hole::strip(c, r),
    };
    let rail = |i| Node::Hole {
        breadboard: 1,
        hole: Hole::rail(RailSide::Bottom, Polarity::Minus, i),
    };
    let wire = |a, b| Wire { a, b };
    CircuitSpec {
        breadboards: vec![
            BreadboardSpec::new(0, BreadboardPreset::Full),
            BreadboardSpec::new(1, BreadboardPreset::Half).at(GridPos::new(0, 30), 0),
        ],
        wires: vec![
            wire(Node::BoardPin("D13".into()), h('a', 10)),
            wire(Node::BoardPin("GND".into()), rail(0)),
            wire(h('a', 14), rail(3)),
        ],
        components: vec![
            PlacedComponent {
                id: "led1".into(),
                component: "led".into(),
                holes: vec![(1, Hole::strip('b', 10)), (1, Hole::strip('b', 11))],
            },
            PlacedComponent {
                id: "r1".into(),
                component: "resistor".into(),
                holes: vec![(1, Hole::strip('c', 11)), (1, Hole::strip('c', 14))],
            },
        ],
    }
}

#[test]
fn led_blinks_on_second_breadboard() {
    run_spec(
        "uno",
        include_str!("../../firmware/out/blink_uno.hex"),
        &spec_second_breadboard(),
    );
}
