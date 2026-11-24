//! `Mcu::run_cycles` defers peripheral ticks between events. It must be exactly equivalent to
//! stepping with `Mcu::step` (a tick after every instruction): same CPU state, same pin
//! events and levels, same serial frames (with cycle stamps), same peripheral registers at
//! every chunk boundary. Fixtures: firmware/out/*.hex (Arduino AVR core, LGPL; test only).
use pinboard_core::board::Board;
use pinboard_core::mcu::assemble::{mcu_for_board, McuHandles, McuOptions};
use pinboard_core::mcu::{Mcu, PinEvent};

fn boot(board: &str, hex: &str) -> (Mcu, McuHandles) {
    let path = format!(
        "{}/../boards/{board}/board.toml",
        env!("CARGO_MANIFEST_DIR")
    );
    let b = Board::load(path).unwrap();
    let (mut mcu, h) = mcu_for_board(&b, McuOptions::default()).unwrap();
    mcu.load_hex(hex).unwrap();
    (mcu, h)
}

/// Registers that expose peripheral state (PINx, TIFRn, TCNTn, UCSR0A, ADC; the same
/// addresses exist on both chips, and extra reads are harmless).
const WATCH: [u16; 16] = [
    0x23, 0x26, 0x29, 0x35, 0x36, 0x37, 0x46, 0x84, 0x85, 0xB2, 0xC0, 0x78, 0x79, 0x7A, 0x24, 0x27,
];

#[derive(Debug, PartialEq)]
struct Observed {
    cycles: u64,
    pc: u32,
    sp: u16,
    sreg: u8,
    regs: Vec<u8>,
    watch: Vec<u8>,
    events: Vec<PinEvent>,
    levels: Vec<bool>,
    tx: Vec<(u8, u64)>,
}

fn observe(mcu: &mut Mcu, h: &McuHandles) -> Observed {
    let events = mcu.with_pins(|p| p.drain_events());
    let levels = mcu.with_pins(|p| (0..70u8).map(|i| p.read_pin(i)).collect());
    let tx = h
        .usarts
        .iter()
        .flat_map(|u| u.take_tx_frames())
        .map(|f| (f.data as u8, f.cycle))
        .collect();
    let watch = WATCH.iter().map(|&a| mcu.cpu.read_data(a)).collect();
    Observed {
        cycles: mcu.cpu.cycles,
        pc: mcu.cpu.pc,
        sp: mcu.cpu.sp(),
        sreg: mcu.cpu.sreg(),
        regs: (0..32).map(|r| mcu.cpu.reg(r)).collect(),
        watch,
        events,
        levels,
        tx,
    }
}

fn step_cycles(mcu: &mut Mcu, n: u64) {
    let target = mcu.cpu.cycles + n;
    while mcu.cpu.cycles < target {
        mcu.step().unwrap();
    }
}

/// Run both MCUs through the same chunk schedule and stimuli, comparing after each chunk.
/// Returns (pin events, serial frames) seen, so callers can assert the run was not vacuous.
fn compare(board: &str, hex: &str, total: u64, chunks: &[u64], stimuli: bool) -> (usize, usize) {
    let (mut a, ha) = boot(board, hex);
    let (mut b, hb) = boot(board, hex);
    let (mut events, mut frames) = (0, 0);
    let mut i = 0usize;
    while a.cpu.cycles < total {
        let n = chunks[i % chunks.len()];
        i += 1;
        if stimuli {
            // The same external inputs on both, applied between chunks.
            if i.is_multiple_of(53) {
                ha.usarts[0].push_rx(b"x");
                hb.usarts[0].push_rx(b"x");
            }
            if i.is_multiple_of(31) {
                let lvl = Some(i.is_multiple_of(62));
                a.with_pins(|p| p.set_external(2, lvl));
                b.with_pins(|p| p.set_external(2, lvl));
            }
            if i.is_multiple_of(17) {
                let v = (i % 5) as f32;
                a.with_pins(|p| p.set_external_analog(14, v));
                b.with_pins(|p| p.set_external_analog(14, v));
            }
        }
        let before = a.cpu.cycles;
        step_cycles(&mut a, n);
        b.run_cycles(n).unwrap();
        let oa = observe(&mut a, &ha);
        let ob = observe(&mut b, &hb);
        events += oa.events.len();
        frames += oa.tx.len();
        assert_eq!(
            oa, ob,
            "{board}: diverged in chunk {i} (cycle {before} + {n})"
        );
    }
    (events, frames)
}

macro_rules! hex_for {
    ($sketch:literal, $board:expr) => {
        match $board {
            "uno" => include_str!(concat!("../../firmware/out/", $sketch, "_uno.hex")),
            _ => include_str!(concat!("../../firmware/out/", $sketch, "_mega2560.hex")),
        }
    };
}

/// Chunk sizes in cycles: single steps, odd sizes, and the emulator's chunk sizes.
const SCHEDULES: [&[u64]; 3] = [&[1], &[7, 130, 2000, 33], &[20_000, 1, 4999]];

fn all(hex_of: impl Fn(&str) -> &'static str, total: u64, stimuli: bool) -> (usize, usize) {
    let (mut events, mut frames) = (0, 0);
    for board in ["uno", "mega2560"] {
        for (k, sched) in SCHEDULES.iter().enumerate() {
            // One-cycle chunks are slow to compare; keep that schedule short.
            let t = if k == 0 { total / 20 } else { total };
            let (e, f) = compare(board, hex_of(board), t, sched, stimuli);
            events += e;
            frames += f;
        }
    }
    (events, frames)
}

#[test]
fn blink_matches_stepping() {
    let (events, _) = all(|b| hex_for!("blink_classic", b), 8_000_000, false);
    assert!(events > 10, "blink produced {events} pin events");
}

#[test]
fn serial_matches_stepping() {
    let (_, frames) = all(|b| hex_for!("serial_hello", b), 4_000_000, true);
    assert!(frames > 50, "serial produced {frames} frames");
}

#[test]
fn timer_pwm_matches_stepping() {
    let (events, _) = all(|b| hex_for!("millis_pwm", b), 4_000_000, true);
    assert!(events > 100, "pwm produced {events} pin events");
}

#[test]
fn adc_matches_stepping() {
    all(|b| hex_for!("adc_read", b), 3_000_000, true);
}
