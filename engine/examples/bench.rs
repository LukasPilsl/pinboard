//! Emulator throughput benchmark. Run: `cargo run --release -p pinboard-engine --example bench`
//! (plain `cargo run` for the dev profile). See docs/emulator-performance.md.
use pinboard_core::board::Board;
use pinboard_core::circuit::{
    BreadboardPreset, BreadboardSpec, CircuitSpec, Hole, Node, PlacedComponent, Polarity, RailSide,
    Wire,
};
use pinboard_core::mcu::assemble::{mcu_for_board, McuOptions};
use pinboard_engine::emulator::{Command, EmulatorHandle};
use pinboard_engine::state::MAX_SPEED;
use std::path::PathBuf;
use std::time::{Duration, Instant};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn hole(c: char, r: u32) -> Node {
    Node::Hole {
        breadboard: 0,
        hole: Hole::strip(c, r),
    }
}

/// D13 -> LED -> 220 ohm -> GND.
fn led_spec() -> CircuitSpec {
    let rail = |i| Node::Hole {
        breadboard: 0,
        hole: Hole::rail(RailSide::Bottom, Polarity::Minus, i),
    };
    let part = |id: &str, c: &str, h: &[(char, u32)]| PlacedComponent {
        id: id.into(),
        component: c.into(),
        holes: h.iter().map(|&(c, r)| (0, Hole::strip(c, r))).collect(),
    };
    let w = |a, b| Wire { a, b };
    CircuitSpec {
        breadboards: vec![BreadboardSpec::new(0, BreadboardPreset::Full)],
        wires: vec![
            w(Node::BoardPin("D13".into()), hole('a', 10)),
            w(Node::BoardPin("GND".into()), rail(0)),
            w(hole('a', 14), rail(3)),
        ],
        components: vec![
            part("led1", "led", &[('b', 10), ('b', 11)]),
            part("r1", "resistor", &[('c', 11), ('c', 14)]),
        ],
    }
}

fn hex_path(board: &str, sketch: &str) -> PathBuf {
    let suffix = if board == "uno" { "uno" } else { "mega2560" };
    root().join(format!("firmware/out/{sketch}_{suffix}.hex"))
}

fn core_bench(board: &str, sketch: &str, peripherals: bool) -> f64 {
    let b = Board::load(root().join(format!("boards/{board}/board.toml"))).unwrap();
    let hex = std::fs::read_to_string(hex_path(board, sketch)).unwrap();
    let (mut mcu, _h) = mcu_for_board(&b, McuOptions::default()).unwrap();
    mcu.load_hex(&hex).unwrap();
    let n = 100_000_000u64;
    let t = Instant::now();
    if peripherals {
        mcu.run_cycles(n).unwrap();
    } else {
        mcu.cpu.run_cycles(n).unwrap();
    }
    mcu.cpu.cycles as f64 / t.elapsed().as_secs_f64() / 1e6
}

fn emu_bench(board: &str, sketch: &str, circuit: bool) -> f64 {
    let h = EmulatorHandle::spawn();
    if circuit {
        h.send(Command::SetCircuit {
            spec: Box::new(led_spec()),
            extra: vec![],
        });
    }
    h.send(Command::Load {
        board_toml: root().join(format!("boards/{board}/board.toml")),
        hex: std::fs::read_to_string(hex_path(board, sketch)).unwrap(),
    });
    h.send(Command::SetSpeed(MAX_SPEED));
    h.send(Command::Run);
    std::thread::sleep(Duration::from_millis(500));
    let c0 = h.snapshot().cycles;
    let t = Instant::now();
    std::thread::sleep(Duration::from_secs(3));
    let c1 = h.snapshot().cycles;
    (c1 - c0) as f64 / t.elapsed().as_secs_f64() / 1e6
}

fn main() {
    for (board, sketch) in [
        ("uno", "blink_classic"),
        ("mega2560", "blink_classic"),
        ("uno", "serial_hello"),
    ] {
        println!(
            "{board:9} {sketch:14} cpu-only         {:7.1} Mcycles/s",
            core_bench(board, sketch, false)
        );
        println!(
            "{board:9} {sketch:14} mcu+peripherals  {:7.1} Mcycles/s",
            core_bench(board, sketch, true)
        );
        println!(
            "{board:9} {sketch:14} emulator thread  {:7.1} Mcycles/s",
            emu_bench(board, sketch, false)
        );
        println!(
            "{board:9} {sketch:14} emulator+circuit {:7.1} Mcycles/s",
            emu_bench(board, sketch, true)
        );
    }
}
