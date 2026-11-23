//! Phase 2 end-to-end: real compiled Arduino firmware (firmware/out/*.hex, built by
//! firmware/build.sh) on a fully assembled MCU per board.
//!
//! Test fixture only: the hex files contain code from the Arduino AVR core (LGPL).
use pinboard_core::board::Board;
use pinboard_core::mcu::assemble::{mcu_for_board, McuHandles, McuOptions};
use pinboard_core::mcu::usart::TxFrame;
use pinboard_core::mcu::Mcu;

const CPU_HZ: f64 = 16_000_000.0;
/// 10 bits * (UBRR 103 + 1) * 16 cycles at 9600 baud.
const BYTE_CYCLES: u64 = 16_640;

fn boot(board: &str, hex: &str) -> (Mcu, McuHandles) {
    let path = format!(
        "{}/../boards/{board}/board.toml",
        env!("CARGO_MANIFEST_DIR")
    );
    let board = Board::load(path).unwrap();
    let (mut mcu, handles) = mcu_for_board(&board, McuOptions::default()).unwrap();
    mcu.load_hex(hex).unwrap();
    (mcu, handles)
}

fn run(mcu: &mut Mcu, cycles: u64) {
    let target = mcu.cpu.cycles + cycles;
    while mcu.cpu.cycles < target {
        if let Err(e) = mcu.step() {
            panic!(
                "CPU error at word {:#X} after {} cycles: {e}",
                mcu.cpu.pc, mcu.cpu.cycles
            );
        }
    }
}

/// Split frames into complete lines: (text, cycle of the first byte's completion).
fn lines(frames: &[TxFrame]) -> Vec<(String, u64)> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut start = 0;
    for f in frames {
        if cur.is_empty() {
            start = f.cycle;
        }
        cur.push(f.data as u8 as char);
        if cur.ends_with("\r\n") {
            out.push((cur.trim_end().to_string(), start));
            cur.clear();
        }
    }
    out
}

macro_rules! hex_for {
    ($sketch:literal, $board:expr) => {
        match $board {
            "uno" => include_str!(concat!("../../firmware/out/", $sketch, "_uno.hex")),
            _ => include_str!(concat!("../../firmware/out/", $sketch, "_mega2560.hex")),
        }
    };
}

#[test]
fn serial_hello_uno() {
    serial_hello("uno", hex_for!("serial_hello", "uno"));
}

#[test]
fn serial_hello_mega() {
    serial_hello("mega2560", hex_for!("serial_hello", "mega2560"));
}

/// Simulated 0.6 s (not 1 s) keeps the debug-build runtime near 20 s; still >= 5 lines.
fn serial_hello(board: &str, hex: &str) {
    {
        let (mut mcu, h) = boot(board, hex);
        run(&mut mcu, 9_600_000);
        let frames = h.usarts[0].take_tx_frames();
        let bytes: Vec<u8> = frames.iter().map(|f| f.data as u8).collect();
        let expect: Vec<u8> = b"Hello 42\r\n".repeat(5);
        assert!(
            bytes.starts_with(&expect),
            "{board}: tx = {:?}",
            String::from_utf8_lossy(&bytes)
        );
        // Consecutive bytes of one println are sent back to back: one 10-bit frame apart.
        for (i, w) in frames.windows(2).enumerate() {
            if i % 10 != 9 {
                let d = w[1].cycle - w[0].cycle;
                assert!(
                    (BYTE_CYCLES..BYTE_CYCLES + 200).contains(&d),
                    "{board}: byte {i} gap {d} cycles, expected ~{BYTE_CYCLES}"
                );
            }
        }
        // Lines start ~100 ms (1.6M cycles) apart.
        let ls = lines(&frames);
        for w in ls.windows(2) {
            let d = (w[1].1 - w[0].1) as f64 / CPU_HZ * 1000.0;
            assert!((99.0..=102.0).contains(&d), "{board}: line gap {d} ms");
        }
    }
}

/// Highs and period (cycles) of a PWM pin, from MCU-driven events.
fn measure_duty(mcu: &mut Mcu, pin: u8, cycles: u64) -> f64 {
    // Discard startup events (GPIO init toggles); measure only steady state.
    mcu.with_pins(|p| p.drain_events());
    let target = mcu.cpu.cycles + cycles;
    let mut edges: Vec<(u64, bool)> = Vec::new();
    while mcu.cpu.cycles < target {
        mcu.step().unwrap();
        for ev in mcu.with_pins(|p| p.drain_events()) {
            if ev.pin == pin {
                if let Some(level) = ev.driven {
                    edges.push((mcu.cpu.cycles, level));
                }
            }
        }
    }
    let rises: Vec<u64> = edges.iter().filter(|e| e.1).map(|e| e.0).collect();
    assert!(
        rises.len() >= 4,
        "pin {pin}: only {} rising edges",
        rises.len()
    );
    // Whole periods between the first and last rising edge; sum high time inside them.
    let (t0, t1) = (rises[1], *rises.last().unwrap());
    let mut high = 0u64;
    let mut last_rise = None;
    for &(c, level) in &edges {
        if c < t0 || c > t1 {
            continue;
        }
        if level {
            last_rise = Some(c);
        } else if let Some(r) = last_rise.take() {
            high += c - r;
        }
    }
    high as f64 / (t1 - t0) as f64
}

#[test]
fn millis_and_pwm() {
    // (board, pin, expected OCR/256). Hardware high time is (OCR+1)/256 of the period in fast
    // PWM, (2*OCR+1)/510 in phase-correct (Timer1/3/4 on Arduino): within 1/128 of OCR/256.
    let cases: [(&str, [(u8, f64); 2]); 2] = [
        ("uno", [(9, 64.0 / 256.0), (5, 128.0 / 256.0)]),
        ("mega2560", [(5, 128.0 / 256.0), (6, 64.0 / 256.0)]),
    ];
    for (board, pins) in cases {
        let (mut mcu, h) = boot(board, hex_for!("millis_pwm", board));
        // Skip startup, then watch ~4 slow PWM periods per pin.
        run(&mut mcu, 200_000);
        for (pin, expect) in pins {
            let duty = measure_duty(&mut mcu, pin, 400_000);
            assert!(
                (duty - expect).abs() < 1.5 / 256.0 + 1e-9,
                "{board}: pin {pin} duty {duty}, expected {expect}"
            );
        }
        run(&mut mcu, 8_000_000);
        let ls = lines(&h.usarts[0].take_tx_frames());
        assert!(ls.len() >= 4, "{board}: only {} lines", ls.len());
        let vals: Vec<f64> = ls.iter().map(|l| l.0.parse().unwrap()).collect();
        for (v, (_, cyc)) in vals.iter().zip(&ls) {
            let sim_ms = *cyc as f64 / CPU_HZ * 1000.0;
            assert!(
                (v - sim_ms).abs() <= 3.0,
                "{board}: millis {v} vs sim {sim_ms}"
            );
        }
        for w in vals.windows(2) {
            assert!(
                (98.0..=102.0).contains(&(w[1] - w[0])),
                "{board}: millis step {} in {vals:?}",
                w[1] - w[0]
            );
        }
    }
}

#[test]
fn adc_read() {
    for (board, pin) in [("uno", 14u8), ("mega2560", 54u8)] {
        for (volts, expect) in [(2.5f32, 512i32), (0.0, 0), (5.0, 1023)] {
            let (mut mcu, h) = boot(board, hex_for!("adc_read", board));
            mcu.with_pins(|p| p.set_external_analog(pin, volts));
            run(&mut mcu, 4_000_000);
            let ls = lines(&h.usarts[0].take_tx_frames());
            assert!(ls.len() >= 3, "{board}: only {} lines", ls.len());
            for (l, _) in &ls {
                let v: i32 = l.parse().unwrap();
                assert!(
                    (v - expect).abs() <= 1,
                    "{board}: {volts} V read {v}, expected {expect}"
                );
            }
        }
    }
}
