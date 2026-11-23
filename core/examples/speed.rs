//! Emulation speed measurement: `cargo run --release -p pinboard-core --example speed`.
use pinboard_core::board::Board;
use pinboard_core::mcu::assemble::{mcu_for_board, McuOptions};
use std::time::Instant;

fn main() {
    let cycles: u64 = std::env::args()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(160_000_000);
    let only = std::env::args().nth(2);
    let root = env!("CARGO_MANIFEST_DIR");
    for (board, hex) in [
        ("uno", "serial_hello_uno"),
        ("mega2560", "serial_hello_mega2560"),
    ] {
        if only.as_deref().is_some_and(|o| o != board) {
            continue;
        }
        let board = Board::load(format!("{root}/../boards/{board}/board.toml")).unwrap();
        let (mut mcu, _h) = mcu_for_board(&board, McuOptions::default()).unwrap();
        let text = std::fs::read_to_string(format!("{root}/../firmware/out/{hex}.hex")).unwrap();
        mcu.load_hex(&text).unwrap();
        let t = Instant::now();
        mcu.run_cycles(cycles).unwrap();
        let s = t.elapsed().as_secs_f64();
        let c = mcu.cpu.cycles as f64;
        println!(
            "{hex}: {:.1} Mcycles/s ({:.2}x real time), pc={:#x} cycles={}",
            c / s / 1e6,
            c / s / 16e6,
            mcu.cpu.pc,
            mcu.cpu.cycles
        );
    }
}
