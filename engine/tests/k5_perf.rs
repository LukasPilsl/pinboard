//! Blink at max speed, with and without a circuit, for the K5 overhead comparison (main vs
//! branch). Ignored by default: `K5_MODE=none|led|timed cargo test --release -p pinboard-engine
//! --test k5_perf -- --ignored --nocapture`. Prints `MCYCLES <mode> <value>`.
use pinboard_core::circuit::{
    BreadboardPreset, BreadboardSpec, CircuitSpec, Hole, Node, PlacedComponent, Wire,
};
use pinboard_engine::emulator::{Command, EmulatorHandle};
use std::path::PathBuf;
use std::time::Duration;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..")
}
fn bp(n: &str) -> Node {
    Node::BoardPin(n.into())
}
fn hole(c: char, r: u32) -> Node {
    Node::Hole {
        breadboard: 0,
        hole: Hole::strip(c, r),
    }
}
fn part(id: &str, c: &str, h: &[(char, u32)]) -> PlacedComponent {
    PlacedComponent {
        id: id.into(),
        component: c.into(),
        holes: h.iter().map(|&(c, r)| (0, Hole::strip(c, r))).collect(),
    }
}
fn spec(mode: &str) -> Option<CircuitSpec> {
    let w = |a, b| Wire { a, b };
    match mode {
        "led" => Some(CircuitSpec {
            breadboards: vec![BreadboardSpec::new(0, BreadboardPreset::Full)],
            wires: vec![w(bp("D13"), hole('a', 10)), w(bp("GND"), hole('a', 14))],
            components: vec![
                part("led1", "led", &[('b', 10), ('b', 11)]),
                part("r1", "resistor", &[('c', 11), ('c', 14)]),
            ],
        }),
        // Servo on D13 plus a 74HC595 (ser on D13), both powered.
        "timed" => {
            let mut wires = vec![
                w(bp("GND"), hole('a', 1)),
                w(bp("5V"), hole('a', 2)),
                w(bp("D13"), hole('a', 3)),
                w(bp("D13"), hole('a', 20)),
                w(bp("5V"), hole('a', 35)),
                w(bp("GND"), hole('a', 27)),
            ];
            wires.push(w(bp("D12"), hole('a', 30)));
            Some(CircuitSpec {
                breadboards: vec![BreadboardSpec::new(0, BreadboardPreset::Full)],
                wires,
                components: vec![
                    part("s1", "servo", &[('b', 1), ('b', 2), ('b', 3)]),
                    part(
                        "u1",
                        "74hc595",
                        &(0..16).map(|i| ('b', 20 + i)).collect::<Vec<_>>(),
                    ),
                ],
            })
        }
        _ => None,
    }
}

#[test]
#[ignore]
fn blink_max_speed() {
    let mode = std::env::var("K5_MODE").unwrap_or_else(|_| "none".into());
    let h = EmulatorHandle::spawn();
    if let Some(s) = spec(&mode) {
        h.send(Command::SetCircuit {
            spec: Box::new(s),
            extra: vec![],
        });
    }
    h.send(Command::Load {
        board_toml: root().join("boards/uno/board.toml"),
        hex: std::fs::read_to_string(root().join("firmware/out/blink_uno.hex")).unwrap(),
    });
    h.send(Command::SetSpeed(1000.0));
    h.send(Command::Run);
    std::thread::sleep(Duration::from_millis(1500));
    let s = h.snapshot();
    assert!(
        s.error.is_none() && s.circuit_error.is_none(),
        "{:?}",
        s.circuit_error
    );
    println!("MCYCLES {mode} {:.1}", s.mcycles_per_s);
}
