//! Runs the real compiled blink firmware (firmware/out/*.hex, built from
//! firmware/blink/blink.ino by firmware/build.sh) on the Uno and Mega configs.
//!
//! Test fixture only: the hex files contain code from the Arduino AVR core (LGPL).
use std::cell::Cell;
use std::rc::Rc;

use pinboard_core::board::Board;
use pinboard_core::cpu::{Cpu, IoBus};
use pinboard_core::hex;

const PINB: u16 = 0x23;
const PORTB: u16 = 0x25;
const CYCLE_BUDGET: u64 = 2_000_000;
/// One `_delay_ms(1)` per loop at 16 MHz, so consecutive toggles are ~16000 cycles apart.
const HALF_PERIOD_CYCLES: f64 = 16_000.0;
const TOLERANCE: f64 = 0.05;

/// Minimal PORTB/PINB model: a write to PINB toggles the matching PORTB bits.
struct PortB(Rc<Cell<u8>>);

impl IoBus for PortB {
    fn read(&mut self, addr: u16, stored: u8) -> u8 {
        if addr == PORTB {
            self.0.get()
        } else {
            stored
        }
    }

    fn write(&mut self, addr: u16, value: u8, _stored: u8) -> u8 {
        match addr {
            PORTB => self.0.set(value),
            PINB => self.0.set(self.0.get() ^ value),
            _ => {}
        }
        value
    }
}

fn load_board(name: &str) -> Board {
    let path = format!("{}/../boards/{name}/board.toml", env!("CARGO_MANIFEST_DIR"));
    Board::load(path).unwrap()
}

fn run_blink(board: &str, hex_text: &str, led_bit: u8) {
    let mut cpu = Cpu::new(&load_board(board)).unwrap();
    let portb = Rc::new(Cell::new(0u8));
    cpu.set_io_bus(Box::new(PortB(portb.clone())));
    cpu.load_flash(&hex::load(hex_text).unwrap()).unwrap();

    let mut edges: Vec<u64> = Vec::new();
    let mut last = portb.get() & led_bit;
    while cpu.cycles < CYCLE_BUDGET {
        if let Err(e) = cpu.step() {
            panic!(
                "{board}: CPU error at word {:#X} after {} cycles: {e}",
                cpu.pc, cpu.cycles
            );
        }
        let now = portb.get() & led_bit;
        if now != last {
            edges.push(cpu.cycles);
            last = now;
        }
    }

    assert!(
        edges.len() >= 5,
        "{board}: only {} LED toggles in {CYCLE_BUDGET} cycles",
        edges.len()
    );
    let lo = HALF_PERIOD_CYCLES * (1.0 - TOLERANCE);
    let hi = HALF_PERIOD_CYCLES * (1.0 + TOLERANCE);
    for pair in edges.windows(2) {
        let interval = (pair[1] - pair[0]) as f64;
        assert!(
            (lo..=hi).contains(&interval),
            "{board}: toggle interval {interval} cycles, expected 16000 +/- 5%"
        );
    }
}

#[test]
fn blink_hex_on_uno() {
    run_blink(
        "uno",
        include_str!("../../firmware/out/blink_uno.hex"),
        1 << 5,
    );
}

#[test]
fn blink_hex_on_mega() {
    run_blink(
        "mega2560",
        include_str!("../../firmware/out/blink_mega2560.hex"),
        1 << 7,
    );
}
