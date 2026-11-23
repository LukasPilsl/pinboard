use pinboard_core::cpu::{Cpu, McuConfig};
use pinboard_core::mcu::timer16::{Chip, Timer16};
use pinboard_core::mcu::{Ctx, IrqController, Mcu, Peripheral, PinBus};

// Uno Timer1 (Mega Timer1 shares these addresses).
const A: u16 = 0x80;
const B: u16 = 0x81;
const C: u16 = 0x82;
const CNT: u16 = 0x84;
const ICR: u16 = 0x86;
const OCRA: u16 = 0x88;
const OCRB: u16 = 0x8A;
const TIMSK: u16 = 0x6F;
const TIFR: u16 = 0x36;
const VEC_CAPT: u8 = 10;
const VEC_OVF: u8 = 13;

const TOV: u8 = 1;
const OCFA: u8 = 2;
const OCFB: u8 = 4;
const ICF: u8 = 0x20;

struct Rig {
    t: Timer16,
    irq: IrqController,
    pins: PinBus,
}

impl Rig {
    fn uno() -> Rig {
        Rig::of(Timer16::new(Chip::Atmega328p, 1).unwrap())
    }
    fn of(t: Timer16) -> Rig {
        Rig {
            t,
            irq: IrqController::new(),
            pins: PinBus::new(70),
        }
    }
    fn w(&mut self, addr: u16, v: u8) {
        let mut ctx = Ctx {
            irq: &mut self.irq,
            pins: &mut self.pins,
        };
        self.t.write(addr, v, 0, &mut ctx);
    }
    fn r(&mut self, addr: u16) -> u8 {
        let mut ctx = Ctx {
            irq: &mut self.irq,
            pins: &mut self.pins,
        };
        self.t.read(addr, 0xEE, &mut ctx)
    }
    fn w16(&mut self, addr: u16, v: u16) {
        self.w(addr + 1, (v >> 8) as u8);
        self.w(addr, v as u8);
    }
    fn r16(&mut self, addr: u16) -> u16 {
        let lo = self.r(addr);
        let hi = self.r(addr + 1);
        u16::from(hi) << 8 | u16::from(lo)
    }
    fn tick(&mut self, n: u32) {
        let mut ctx = Ctx {
            irq: &mut self.irq,
            pins: &mut self.pins,
        };
        self.t.tick(n, &mut ctx);
    }
    fn tifr(&mut self) -> u8 {
        self.r(TIFR)
    }
    /// Select WGM, COM bits (A register high bits) and clock select.
    fn mode(&mut self, wgm: u8, com: u8, cs: u8) {
        self.w(A, (wgm & 3) | com);
        self.w(B, ((wgm >> 2) << 3) | cs);
    }
}

fn wgm_name(w: u8) -> String {
    format!("WGM{w}")
}

#[test]
fn normal_overflow_for_every_prescaler() {
    for (cs, div) in [(1u8, 1u32), (2, 8), (3, 64), (4, 256), (5, 1024)] {
        let mut r = Rig::uno();
        r.w16(CNT, 0xFFFF);
        r.mode(0, 0, cs);
        r.tick(div - 1);
        assert_eq!(r.tifr(), 0, "cs {cs}: no overflow before the tick");
        assert_eq!(r.r16(CNT), 0xFFFF);
        r.tick(1);
        assert_eq!(r.tifr(), TOV, "cs {cs}");
        assert_eq!(r.r16(CNT), 0);
        r.w(TIFR, TOV);
        assert_eq!(r.tifr(), 0, "write-1 clears");
    }
    // Full period 65536 * prescaler.
    for (cs, div) in [(1u8, 1u32), (3, 64)] {
        let mut r = Rig::uno();
        r.mode(0, 0, cs);
        r.tick(65536 * div - 1);
        assert_eq!(r.tifr() & TOV, 0);
        r.tick(1);
        assert_eq!(r.tifr() & TOV, TOV);
        r.w(TIFR, TOV);
        r.tick(65536 * div - 1);
        assert_eq!(r.tifr() & TOV, 0);
        r.tick(1);
        assert_eq!(r.tifr() & TOV, TOV);
    }
}

#[test]
fn external_clock_is_stopped() {
    let mut r = Rig::uno();
    r.mode(0, 0, 6);
    r.tick(100_000);
    assert_eq!(r.r16(CNT), 0);
    r.mode(0, 0, 0);
    r.tick(100_000);
    assert_eq!(r.r16(CNT), 0);
}

#[test]
fn ctc_with_ocra_and_icr_top() {
    let mut r = Rig::uno();
    r.mode(4, 0, 0);
    r.w16(OCRB, 0x7FFF);
    r.w16(OCRA, 99);
    r.mode(4, 0, 1);
    r.tick(99);
    assert_eq!(r.tifr(), 0);
    assert_eq!(r.r16(CNT), 99);
    r.tick(1);
    assert_eq!(
        r.tifr(),
        OCFA,
        "flag one clock after TCNT == OCR1A, counter cleared"
    );
    assert_eq!(r.r16(CNT), 0);
    r.w(TIFR, OCFA);
    r.tick(100);
    assert_eq!(r.tifr(), OCFA, "period 100");
    r.tick(5000);
    assert_eq!(r.tifr() & TOV, 0, "TOV only at MAX in CTC");

    let mut r = Rig::uno();
    r.mode(12, 0, 0);
    r.w16(OCRA, 0x7FFF);
    r.w16(OCRB, 0x7FFF);
    r.w16(ICR, 49);
    r.mode(12, 0, 1);
    r.tick(48);
    assert_eq!(r.tifr(), 0);
    r.tick(1);
    assert_eq!(r.tifr(), ICF, "ICF1 when the counter reaches TOP (ICR1)");
    r.w(TIFR, ICF);
    r.tick(1);
    assert_eq!(r.r16(CNT), 0, "cleared after TOP");
    r.tick(49);
    assert_eq!(r.tifr(), ICF, "period 50");
    // A counter set above TOP runs to MAX and wraps (TOV at MAX).
    r.w16(CNT, 60);
    r.w(TIFR, 0xFF);
    r.tick(0xFFFF - 60);
    assert_eq!(r.tifr() & TOV, 0);
    r.tick(1);
    assert_eq!(r.tifr() & TOV, TOV);
}

/// (TOP, first OCF1B tick after the OCR1B buffer write, first TOV tick) per mode.
/// TOP = 20 for ICR1/OCR1A modes, the fixed value otherwise. OCR1B is 0x7FFF (never matches)
/// before the test writes 5 to it.
fn expected(wgm: u8, top: u32) -> (u32, Option<u32>) {
    match wgm {
        0 => (6, Some(65536)),
        4 | 12 => (6, None),
        5..=7 | 14 | 15 => (top + 7, Some(top + 1)),
        1..=3 | 10 | 11 => (2 * top - 4, Some(2 * top)),
        8 | 9 => (2 * top + 6, Some(2 * top)),
        _ => unreachable!(),
    }
}

#[test]
fn every_wgm_mode_top_update_point_and_tov() {
    for wgm in (0u8..=15).filter(|&w| w != 13) {
        let top: u32 = match wgm {
            1 | 5 => 0xFF,
            2 | 6 => 0x1FF,
            3 | 7 => 0x3FF,
            0 => 0xFFFF,
            _ => 20,
        };
        let mut r = Rig::uno();
        // Prime the compare registers in Normal mode (immediate), then select the mode.
        r.mode(0, 0, 0);
        r.w16(OCRA, 20);
        r.w16(OCRB, 0x7FFF);
        r.mode(wgm, 0, 0);
        if matches!(wgm, 8 | 10 | 12 | 14) {
            r.w16(ICR, 20);
        }
        r.w16(CNT, 0);
        r.mode(wgm, 0, 1);
        r.tick(1); // let the TCNT write's compare-block pass; counter now 1
        r.w16(OCRB, 5); // buffered (or immediate) from here
        let (exp_b, exp_tov) = expected(wgm, top);
        let mut first_b = None;
        let mut first_tov = None;
        let mut first_icf = None;
        let mut max = 0u16;
        let limit = if wgm == 0 { 70_000 } else { 2 * top + 20 };
        for t in 2..=limit {
            r.tick(1);
            let f = r.tifr();
            if f & OCFB != 0 && first_b.is_none() {
                first_b = Some(t);
            }
            if f & TOV != 0 && first_tov.is_none() {
                first_tov = Some(t);
            }
            if f & ICF != 0 && first_icf.is_none() {
                first_icf = Some(t);
            }
            if wgm != 0 {
                max = max.max(r.r16(CNT));
            }
        }
        let name = wgm_name(wgm);
        // The write of OCR1B happened after tick 1, so immediate modes see old == 5 at tick 6.
        assert_eq!(first_b, Some(exp_b), "{name}: OCF1B tick");
        assert_eq!(first_tov, exp_tov, "{name}: TOV tick");
        if wgm != 0 {
            assert_eq!(u32::from(max), top, "{name}: TOP");
        }
        if matches!(wgm, 8 | 10 | 12 | 14) {
            assert_eq!(first_icf, Some(top), "{name}: ICF at TOP");
        } else {
            assert_eq!(first_icf, None, "{name}: no ICF");
        }
    }
}

#[test]
fn reserved_mode_counts_like_normal_and_never_panics() {
    let mut r = Rig::uno();
    r.mode(13, 0xF0, 1);
    r.tick(65536);
    assert_eq!(r.tifr() & TOV, TOV);
    assert!(r.pins.pin(9).is_some());
}

#[test]
fn temp_register_semantics() {
    let mut r = Rig::uno();
    // Write: high byte is held in TEMP, TCNT changes when the low byte is written.
    r.w(CNT + 1, 0x12);
    assert_eq!(
        r.r16(CNT) & 0xFF00,
        0,
        "high write alone does not change TCNT"
    );
    r.w(CNT + 1, 0x12); // the read above reloaded TEMP
    r.w(CNT, 0x34);
    assert_eq!(r.r16(CNT), 0x1234);
    // Read: the low read snapshots the high byte into TEMP; the high read returns the snapshot.
    r.w16(CNT, 0x12FF);
    r.mode(0, 0, 1);
    assert_eq!(r.r(CNT), 0xFF);
    r.tick(10); // counter now 0x1309
    assert_eq!(r.r(CNT + 1), 0x12, "snapshot, not the live high byte");
    assert_eq!(r.r16(CNT), 0x1309);
    // OCR reads do not use TEMP.
    r.w16(OCRA, 0xABCD);
    assert_eq!(r.r(CNT), 0x09); // loads TEMP with the TCNT high byte
    let tcnt_hi = r.r(CNT + 1);
    assert_eq!(r.r(OCRA + 1), 0xAB, "OCR high byte read directly");
    assert_eq!(r.r(CNT + 1), tcnt_hi, "TEMP untouched by the OCR read");
    assert_eq!(r.r(OCRA), 0xCD);
    // ICR is TOP only in WGM 8/10/12/14; writes elsewhere are ignored.
    r.mode(0, 0, 1);
    r.w16(ICR, 0x1111);
    assert_eq!(r.r16(ICR), 0);
    r.mode(14, 0, 1);
    r.w16(ICR, 0x1111);
    assert_eq!(r.r16(ICR), 0x1111);
}

#[test]
fn tcnt_write_blocks_compare_on_next_clock() {
    let mut r = Rig::uno();
    r.w16(OCRA, 100);
    r.w16(CNT, 100);
    r.mode(0, 0, 1);
    r.tick(1);
    assert_eq!(r.tifr() & OCFA, 0, "match blocked");
    r.w16(CNT, 99);
    r.tick(1);
    assert_eq!(r.tifr() & OCFA, 0, "blocked tick (99 -> 100)");
    r.tick(1);
    assert_eq!(r.tifr() & OCFA, OCFA, "match when leaving 100");
}

fn pwm_levels(r: &mut Rig, pin: u8, ticks: usize) -> Vec<bool> {
    (0..ticks)
        .map(|_| {
            r.tick(1);
            r.pins.read_pin(pin)
        })
        .collect()
}

#[test]
fn fast_pwm_8bit_waveform_on_oc1a_and_oc1b() {
    let mut r = Rig::uno();
    r.pins.set_mcu(9, true, false, false);
    r.pins.set_mcu(10, true, false, false);
    r.pins.drain_events();
    r.mode(0, 0, 0);
    r.w16(OCRA, 128);
    r.w16(OCRB, 64);
    r.mode(5, 0x80 | 0x20, 1); // COM1A = COM1B = 2 (non-inverting)
    let a_and_b: Vec<(bool, bool)> = (0..256 * 3)
        .map(|_| {
            r.tick(1);
            (r.pins.read_pin(9), r.pins.read_pin(10))
        })
        .collect();
    // Second period: ticks 257..=512 (indices 256..512). Rising edge at the wrap (tick 256).
    let per = &a_and_b[256..512];
    assert_eq!(
        per.iter().filter(|x| x.0).count(),
        129,
        "OC1A high OCR+1 of 256"
    );
    assert_eq!(
        per.iter().filter(|x| x.1).count(),
        65,
        "OC1B high OCR+1 of 256"
    );
    assert_eq!(
        &a_and_b[256..512],
        &a_and_b[512..768],
        "periodic with period 256"
    );
    // Exact edges: set after tick 256 (index 255), cleared after tick 256+129.
    assert!(a_and_b[255].0 && !a_and_b[256 + 128].0 && a_and_b[256 + 127].0);
    let ev = r.pins.drain_events();
    assert!(ev.iter().any(|e| e.pin == 9) && ev.iter().any(|e| e.pin == 10));
}

#[test]
fn fast_pwm_extremes_and_inverting() {
    // OCR = TOP: constantly high; OCR = 0: one-clock spike; inverting mirrors.
    for (ocr, high) in [(255u16, 256usize), (0, 1), (200, 201)] {
        let mut r = Rig::uno();
        r.pins.set_mcu(9, true, false, false);
        r.mode(0, 0, 0);
        r.w16(OCRA, ocr);
        r.mode(5, 0x80, 1);
        r.tick(512);
        let lv = pwm_levels(&mut r, 9, 256);
        assert_eq!(lv.iter().filter(|&&x| x).count(), high, "OCR1A={ocr}");
        let mut ri = Rig::uno();
        ri.pins.set_mcu(9, true, false, false);
        ri.mode(0, 0, 0);
        ri.w16(OCRA, ocr);
        ri.mode(5, 0xC0, 1); // COM1A = 3 inverting
        ri.tick(512);
        let li = pwm_levels(&mut ri, 9, 256);
        assert_eq!(li.iter().filter(|&&x| x).count(), 256 - high, "inverting");
    }
}

#[test]
fn phase_correct_8bit_symmetric_period() {
    let mut r = Rig::uno();
    r.pins.set_mcu(9, true, false, false);
    r.mode(0, 0, 0);
    r.w16(OCRA, 64);
    r.mode(1, 0x80, 1);
    // Skip the first period (OCR update happens at TOP). Period is 2 * 255 = 510.
    r.tick(1020);
    let lv = pwm_levels(&mut r, 9, 510 * 2);
    assert_eq!(&lv[..510], &lv[510..], "period 510");
    assert_eq!(
        lv[..510].iter().filter(|&&x| x).count(),
        128,
        "high 2 * OCR clocks"
    );
    // After tick 1020 the counter is at BOTTOM (0). Index i holds the level after tick
    // 1020 + 1 + i. Level after BOTTOM + k mirrors level after BOTTOM - k within one clock.
    let at = |k: i32| lv[(k - 1).rem_euclid(510) as usize];
    let mut asym = 0;
    for k in 1..255 {
        if at(k) != at(-k) {
            asym += 1;
        }
    }
    assert!(
        asym <= 2,
        "symmetric around BOTTOM up to the one-clock comparator delay"
    );
    // Falling-edge to rising-edge distances are exact.
    let rises = (0..510).filter(|&i| !lv[(i + 509) % 510] && lv[i]).count();
    assert_eq!(rises, 1);
    // Extremes: OCR = TOP constantly high, OCR = 0 constantly low.
    for (ocr, expect) in [(255u16, true), (0, false)] {
        let mut r = Rig::uno();
        r.pins.set_mcu(9, true, false, false);
        r.mode(0, 0, 0);
        r.w16(OCRA, ocr);
        r.mode(1, 0x80, 1);
        r.tick(1020);
        let lv = pwm_levels(&mut r, 9, 510);
        assert!(lv.iter().all(|&x| x == expect), "OCR={ocr}");
    }
}

#[test]
fn ctc_toggle_period_and_foc_and_disconnect() {
    let mut r = Rig::uno();
    r.pins.set_mcu(9, true, false, false);
    r.pins.drain_events();
    r.mode(4, 0x40, 0); // COM1A = 1 toggle
    r.w16(OCRA, 9);
    r.mode(4, 0x40, 1);
    let lv = pwm_levels(&mut r, 9, 100);
    // Toggles every 10 clocks: level changes after ticks 10, 20, ...
    for (i, &l) in lv.iter().enumerate() {
        assert_eq!(l, (i + 1) / 10 % 2 == 1, "tick {}", i + 1);
    }
    // FOC1A strobe forces a toggle without a flag.
    let before = r.pins.read_pin(9);
    r.w(C, 0x80);
    assert_eq!(r.pins.read_pin(9), !before);
    assert_eq!(r.r(C), 0, "FOC reads zero");
    // COM = 0 disconnects: PORT level (low) applies again.
    r.w(A, 0x00);
    assert!(!r.pins.read_pin(9));
    // Fast PWM: COM=1 on OC1B is not a connected mode.
    let mut r = Rig::uno();
    r.pins.set_mcu(10, true, false, false);
    r.mode(5, 0x10, 1);
    r.tick(1000);
    assert!(!r.pins.read_pin(10));
    assert_eq!(r.pins.pin(10).unwrap().override_level, None);
}

#[test]
fn input_capture_edges_and_noise_canceler() {
    // Rising edge select.
    let mut r = Rig::uno();
    r.pins.set_external(8, Some(false));
    r.mode(0, 0, 1);
    r.w(B, 0x40 | 1); // ICES1 = rising, CS = 1
    r.tick(1);
    r.tick(9);
    r.pins.set_external(8, Some(true));
    r.tick(1);
    assert_eq!(r.tifr() & ICF, ICF);
    assert_eq!(r.r16(ICR), 11, "TCNT latched on the tick of the edge");
    // Falling edge is ignored with ICES1 = rising.
    r.w(TIFR, ICF);
    r.pins.set_external(8, Some(false));
    r.tick(5);
    assert_eq!(r.tifr() & ICF, 0);
    // Falling edge select.
    r.w(B, 1);
    r.pins.set_external(8, Some(true));
    r.tick(3);
    assert_eq!(r.tifr() & ICF, 0, "rising ignored");
    r.pins.set_external(8, Some(false));
    r.tick(1);
    assert_eq!(r.tifr() & ICF, ICF);
    let cap = r.r16(ICR);
    assert_eq!(cap, r.r16(CNT), "captured the counter value of that tick");

    // Noise canceler: 4 equal samples needed, so the capture is 4 clocks late.
    let mut r = Rig::uno();
    r.pins.set_external(8, Some(false));
    r.w(B, 0x80 | 0x40 | 1);
    r.tick(10); // counter 10, filter initialised low
    r.pins.set_external(8, Some(true));
    r.tick(3);
    assert_eq!(r.tifr() & ICF, 0, "3 samples are not enough");
    r.tick(1);
    assert_eq!(r.tifr() & ICF, ICF);
    assert_eq!(r.r16(ICR), 14);
    // A 2-clock glitch is filtered out.
    let mut r = Rig::uno();
    r.pins.set_external(8, Some(false));
    r.w(B, 0x80 | 0x40 | 1);
    r.tick(10);
    r.pins.set_external(8, Some(true));
    r.tick(2);
    r.pins.set_external(8, Some(false));
    r.tick(20);
    assert_eq!(r.tifr() & ICF, 0, "glitch filtered");
    // Capture inside one large span lands on the right tick.
    let mut r = Rig::uno();
    r.pins.set_external(8, Some(false));
    r.w(B, 0x80 | 0x40 | 1);
    r.tick(10);
    r.pins.set_external(8, Some(true));
    r.tick(100);
    assert_eq!(r.r16(ICR), 14, "captured at the 4th clock of the span");
    assert_eq!(r.r16(CNT), 110);
}

#[test]
fn interrupt_flags_enable_clear_and_ack() {
    let mut r = Rig::uno();
    r.w(TIMSK, TOV | 0x40); // bit 6 does not exist
    assert_eq!(r.r(TIMSK), TOV);
    r.w16(CNT, 0xFFFF);
    r.mode(0, 0, 1);
    r.tick(1);
    assert!(r.irq.is_pending(VEC_OVF));
    r.w(TIMSK, 0);
    assert!(
        !r.irq.is_pending(VEC_OVF),
        "disabling clears the pending bit"
    );
    r.w(TIMSK, TOV);
    assert!(r.irq.is_pending(VEC_OVF), "flag still set: raised again");
    r.w(TIFR, TOV);
    assert!(
        !r.irq.is_pending(VEC_OVF),
        "clearing the flag clears pending"
    );
    assert_eq!(r.tifr(), 0);
    // Not raised when only the flag is set.
    r.w(TIMSK, 0);
    r.tick(65536);
    assert_eq!(r.tifr() & TOV, TOV);
    assert!(!r.irq.is_pending(VEC_OVF));
    // Hardware ack clears the flag.
    r.w(TIMSK, TOV);
    let v = r.irq.acknowledge();
    assert_eq!(v, Some(VEC_OVF));
    let mut ctx = Ctx {
        irq: &mut r.irq,
        pins: &mut r.pins,
    };
    r.t.on_irq_ack(VEC_OVF, &mut ctx);
    assert_eq!(r.tifr() & TOV, 0);
    // Capture interrupt vector.
    r.w(TIMSK, ICF);
    r.pins.set_external(8, Some(false));
    r.w(B, 0x40 | 1);
    r.tick(2);
    r.pins.set_external(8, Some(true));
    r.tick(1);
    assert!(r.irq.is_pending(VEC_CAPT));
}

fn mcu(chip: Chip, words: &[(usize, u16)]) -> Mcu {
    let cfg = match chip {
        Chip::Atmega328p => McuConfig::atmega328p(),
        Chip::Atmega2560 => McuConfig::atmega2560(),
    };
    let mut cpu = Cpu::from_config(cfg);
    cpu.flash.iter_mut().for_each(|w| *w = 0); // NOP
    for &(i, w) in words {
        cpu.flash[i] = w;
    }
    let ps: Vec<Box<dyn Peripheral>> = Timer16::all(chip)
        .into_iter()
        .map(|t| Box::new(t) as Box<dyn Peripheral>)
        .collect();
    Mcu::new(cpu, ps).unwrap()
}

const SEI: u16 = 0x9478;
const RETI: u16 = 0x9518;

fn run_until_entry(m: &mut Mcu, max: u32) -> Option<(u32, u32)> {
    for i in 0..max {
        let pc = m.cpu.pc;
        let c = m.step().unwrap();
        if c > 1 && m.cpu.pc != pc + 1 {
            return Some((i, c));
        }
    }
    None
}

#[test]
fn interrupt_entry_cycles_uno_and_mega() {
    // Uno: TIMER1_OVF is vector 13 = word 26; entry takes 4 cycles.
    let mut m = mcu(Chip::Atmega328p, &[(0, SEI), (26, RETI)]);
    m.cpu.write_data(TIMSK, TOV);
    m.cpu.write_data(CNT + 1, 0xFF);
    m.cpu.write_data(CNT, 0xF0);
    m.cpu.write_data(B, 1);
    let (_, c) = run_until_entry(&mut m, 100).expect("interrupt taken");
    assert_eq!(c, 4);
    assert_eq!(m.cpu.pc, 26);
    assert_eq!(m.cpu.read_data(TIFR) & TOV, 0, "flag cleared on entry");

    // Mega: TIMER1_OVF is vector 20 = word 40; entry takes 5 cycles.
    let mut m = mcu(Chip::Atmega2560, &[(0, SEI), (40, RETI)]);
    m.cpu.write_data(TIMSK, TOV);
    m.cpu.write_data(CNT + 1, 0xFF);
    m.cpu.write_data(CNT, 0xF0);
    m.cpu.write_data(B, 1);
    let (_, c) = run_until_entry(&mut m, 100).expect("interrupt taken");
    assert_eq!(c, 5);
    assert_eq!(m.cpu.pc, 40);
}

#[test]
fn mega_timers_3_4_5_have_their_own_addresses_vectors_and_pins() {
    // (base, TIMSK, TIFR, OVF vector, COMPA vector, OC pins A/B/C)
    let timers = [
        (0x90u16, 0x71u16, 0x38u16, 35u8, 32u8, [5u8, 2, 3]),
        (0xA0, 0x72, 0x39, 45, 42, [6, 7, 8]),
        (0x120, 0x73, 0x3A, 50, 47, [46, 45, 44]),
    ];
    let mut m = mcu(Chip::Atmega2560, &[]);
    for (n, &(base, timsk, tifr, ovf, compa, pins)) in timers.iter().enumerate() {
        for p in pins {
            m.with_pins(|b| b.set_mcu(p, true, false, false));
        }
        m.cpu.write_data(timsk, TOV | OCFA);
        m.cpu.write_data(base + 5, 0xFF); // TCNT high
        m.cpu.write_data(base + 4, 0xFE); // TCNT low: 0xFFFE
        m.cpu.write_data(base + 9, 0);
        m.cpu.write_data(base + 8, 1); // OCRnA = 1
                                       // Fast-PWM-less: CTC off, Normal mode with COMnA/B/C = set on match (3).
        m.cpu.write_data(base, 0xFC);
        m.cpu.write_data(base + 1, 1);
        m.run_cycles(2).unwrap();
        assert_eq!(
            m.cpu.read_data(tifr) & TOV,
            TOV,
            "timer {n}: TOV at its own TIFR"
        );
        m.with_irq(|i| assert!(i.is_pending(ovf), "OVF vector {ovf}"));
        m.run_cycles(2).unwrap();
        m.with_irq(|i| assert!(i.is_pending(compa), "COMPA vector {compa}"));
        // Counter 0xFFFE -> wraps; compare A at 1 sets OCnA/B/C (COM=3) only for A (OCRB = 0
        // matched earlier, OCRC = 0): all three channels matched at 0 or 1 and set high.
        for p in pins {
            assert!(m.with_pins(|b| b.read_pin(p)), "timer {n} pin {p}");
        }
        m.cpu.write_data(base + 1, 0);
        // Other timers are untouched.
        for (k, &(_, _, other_tifr, ..)) in timers.iter().enumerate() {
            if k > n {
                assert_eq!(m.cpu.read_data(other_tifr), 0, "timer {k} untouched");
            }
        }
    }
}

#[test]
fn chip_register_layout() {
    // The 328P has no OCR1C and no TCCR1A COM1C bits; the 2560 has both.
    let mut m = mcu(Chip::Atmega328p, &[]);
    m.cpu.write_data(A, 0xFF);
    assert_eq!(m.cpu.read_data(A), 0xF3);
    m.cpu.write_data(0x8C, 0x55); // not owned: plain RAM
    assert_eq!(m.cpu.read_data(0x8C), 0x55);
    let mut m = mcu(Chip::Atmega2560, &[]);
    m.cpu.write_data(A, 0xFF);
    assert_eq!(m.cpu.read_data(A), 0xFF);
    m.cpu.write_data(0x8D, 0x12);
    m.cpu.write_data(0x8C, 0x34);
    assert_eq!(m.cpu.read_data(0x8D), 0x12);
    assert_eq!(m.cpu.read_data(0x8C), 0x34);
    assert!(Timer16::new(Chip::Atmega328p, 3).is_none());
    assert!(Timer16::new(Chip::Atmega2560, 2).is_none());
}

/// Same setup stepped one clock at a time and in odd-sized chunks must agree exactly.
#[test]
fn bulk_advance_equals_single_steps() {
    let chunks = [1u32, 2, 3, 5, 17, 100, 1000, 4093, 12_345, 70_001];
    for wgm in (0u8..=15).filter(|&w| w != 13) {
        for com in [0x00u8, 0xA0, 0xF0, 0x50] {
            let build = || {
                let mut r = Rig::uno();
                r.pins.set_mcu(9, true, false, false);
                r.pins.set_mcu(10, true, false, false);
                r.mode(0, 0, 0);
                r.w16(OCRA, 300);
                r.w16(OCRB, 120);
                r.mode(wgm, 0, 0);
                if matches!(wgm, 8 | 10 | 12 | 14) {
                    r.w16(ICR, 777);
                }
                r.mode(wgm, com, 1);
                r
            };
            let (mut a, mut b) = (build(), build());
            for &n in &chunks {
                a.tick(n);
                for _ in 0..n {
                    b.tick(1);
                }
                let tag = format!("wgm {wgm} com {com:#x} after {n}");
                assert_eq!(a.r16(CNT), b.r16(CNT), "{tag}: TCNT");
                assert_eq!(a.tifr(), b.tifr(), "{tag}: TIFR");
                assert_eq!(a.pins.read_pin(9), b.pins.read_pin(9), "{tag}: OC1A");
                assert_eq!(a.pins.read_pin(10), b.pins.read_pin(10), "{tag}: OC1B");
                assert_eq!(
                    a.pins.drain_events(),
                    b.pins.drain_events(),
                    "{tag}: events"
                );
                a.w(TIFR, 0xFF);
                b.w(TIFR, 0xFF);
            }
        }
    }
}

#[test]
fn arbitrary_register_writes_never_panic() {
    let mut seed = 0x1234_5678_9ABC_DEF1u64;
    let mut next = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    for chip in [Chip::Atmega328p, Chip::Atmega2560] {
        for t in Timer16::all(chip) {
            let ranges: Vec<_> = t.addresses().to_vec();
            let addrs: Vec<u16> = ranges.iter().flat_map(|r| r.clone()).collect();
            let mut r = Rig::of(t);
            for p in 0..70u8 {
                r.pins.set_mcu(p, true, false, false);
            }
            for _ in 0..4000 {
                let x = next();
                let addr = addrs[(x % addrs.len() as u64) as usize];
                match (x >> 8) % 4 {
                    0 => {
                        r.r(addr);
                    }
                    1 => r.tick(((x >> 16) % 3000) as u32),
                    _ => r.w(addr, (x >> 24) as u8),
                }
            }
            let mut ctx = Ctx {
                irq: &mut r.irq,
                pins: &mut r.pins,
            };
            r.t.reset();
            r.t.tick(10, &mut ctx);
        }
    }
}
