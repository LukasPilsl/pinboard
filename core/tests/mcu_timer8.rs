use pinboard_core::cpu::{Cpu, McuConfig};
use pinboard_core::mcu::regmap_atmega328p as r;
use pinboard_core::mcu::timer8::{Timer8, Variant};
use pinboard_core::mcu::{regmap_atmega2560 as r2560, Mcu};

const RJMP_SELF: u16 = 0xCFFF;
const SEI: u16 = 0x9478;
const RETI: u16 = 0x9518;
const ADIW_R24_1: u16 = 0x9601;

const OC0A_UNO: u8 = 6;
const OC0B_UNO: u8 = 5;

/// Reset vector jumps to word 128 (SEI, then spin). ISR slot of `vector` counts into r25:r24.
fn machine(variant: Variant, counted_vectors: &[u8]) -> Mcu {
    let cfg = match variant {
        Variant::Atmega328p => McuConfig::atmega328p(),
        Variant::Atmega2560 => McuConfig::atmega2560(),
    };
    let mut cpu = Cpu::from_config(cfg);
    cpu.flash[0] = 0xC07F; // rjmp +127 -> word 128
    cpu.flash[128] = SEI;
    cpu.flash[129] = 0x0000; // nop: keeps the loop 2-cycle aligned to the cycle counter
    cpu.flash[130] = RJMP_SELF;
    for &v in counted_vectors {
        cpu.flash[v as usize * 2] = ADIW_R24_1;
        cpu.flash[v as usize * 2 + 1] = RETI;
    }
    Mcu::new(
        cpu,
        vec![
            Box::new(Timer8::timer0(variant)),
            Box::new(Timer8::timer2(variant)),
        ],
    )
    .unwrap()
}

fn uno() -> Mcu {
    machine(Variant::Atmega328p, &[r::VEC_TIMER0_OVF])
}

fn count(m: &Mcu) -> u16 {
    m.cpu.reg_pair(24)
}

fn set_output(m: &Mcu, pin: u8) {
    m.with_pins(|p| p.set_mcu(pin, true, false, false));
}

/// Run `cycles` and return (cycle, level) for each change of `pin`, starting from the level
/// at the start.
fn waveform(m: &mut Mcu, pin: u8, cycles: u64) -> Vec<(u64, bool)> {
    let start = m.cpu.cycles;
    let mut last = m.with_pins(|p| p.read_pin(pin));
    let mut out = Vec::new();
    let target = start + cycles;
    while m.cpu.cycles < target {
        m.step().unwrap();
        let now = m.with_pins(|p| p.read_pin(pin));
        if now != last {
            out.push((m.cpu.cycles - start, now));
            last = now;
        }
    }
    out
}

#[test]
fn normal_overflow_every_256_prescaled_cycles_with_interrupt() {
    for (cs, div) in [(1u8, 1u64), (2, 8), (3, 64), (4, 256), (5, 1024)] {
        let mut m = uno();
        m.cpu.write_data(r::TCCR0B, cs);
        m.cpu.write_data(r::TIMSK0, 1);
        let period = 256 * div;
        m.run_cycles(period * 10 + 40).unwrap();
        assert_eq!(count(&m), 10, "cs={cs}: ISR entries");
        assert!(!m.with_irq(|i| i.is_pending(r::VEC_TIMER0_OVF)));
    }
}

#[test]
fn overflow_flag_timing_is_exact() {
    let mut m = uno();
    m.cpu.write_data(r::TCCR0B, 2); // /8, no interrupt enabled
    m.run_cycles(2046).unwrap();
    assert_eq!(m.cpu.read_data(r::TCNT0), 255);
    assert_eq!(m.cpu.read_data(r::TIFR0) & 1, 0);
    m.run_cycles(2).unwrap();
    assert_eq!(m.cpu.read_data(r::TCNT0), 0);
    assert_eq!(m.cpu.read_data(r::TIFR0) & 1, 1);
    // No interrupt without TOIE0.
    assert!(!m.with_irq(|i| i.is_pending(r::VEC_TIMER0_OVF)));
}

#[test]
fn flags_clear_by_writing_one_and_irq_follows() {
    let mut m = uno();
    m.cpu.write_data(r::TCCR0B, 1);
    m.cpu.write_data(r::OCR0A, 10);
    m.cpu.write_data(r::OCR0B, 20);
    m.cpu.write_data(r::TIMSK0, 0);
    m.run_cycles(300).unwrap();
    assert_eq!(m.cpu.read_data(r::TIFR0), 7);
    m.cpu.write_data(r::TIFR0, 0); // writing 0 changes nothing
    assert_eq!(m.cpu.read_data(r::TIFR0), 7);
    // Enabling with the flag already set raises the interrupt; clearing the flag drops it.
    m.cpu.write_data(r::TIMSK0, 1);
    assert!(m.with_irq(|i| i.is_pending(r::VEC_TIMER0_OVF)));
    m.cpu.write_data(r::TIFR0, 1);
    assert!(!m.with_irq(|i| i.is_pending(r::VEC_TIMER0_OVF)));
    assert_eq!(m.cpu.read_data(r::TIFR0), 6);
    m.cpu.write_data(r::TIFR0, 6);
    assert_eq!(m.cpu.read_data(r::TIFR0), 0);
}

#[test]
fn ctc_with_ocr0a_toggles_pin_and_sets_flag() {
    let mut m = uno();
    set_output(&m, OC0A_UNO);
    m.cpu.write_data(r::OCR0A, 99);
    m.cpu.write_data(r::TCCR0A, 0x42); // COM0A=toggle, WGM=CTC
    m.cpu.write_data(r::TCCR0B, 2); // /8
    let w = waveform(&mut m, OC0A_UNO, 8 * 100 * 6 + 8);
    // Match leaves TCNT=99 on timer clock 100: toggle every 100 clocks of 8 cycles.
    let t: Vec<u64> = w.iter().map(|e| e.0).collect();
    assert_eq!(t, [800, 1600, 2400, 3200, 4000, 4800]);
    assert!(w[0].1, "first toggle goes high");
    assert_eq!(m.cpu.read_data(r::TIFR0) & 2, 2);
    assert_eq!(
        m.cpu.read_data(r::TIFR0) & 1,
        0,
        "TOV never set with TOP=99"
    );
}

#[test]
fn fast_pwm_analog_write_duty() {
    let mut m = uno();
    set_output(&m, OC0B_UNO);
    m.cpu.write_data(r::OCR0B, 128);
    m.cpu.write_data(r::TCCR0A, 0x23); // COM0B=clear on match, fast PWM
    m.cpu.write_data(r::TCCR0B, 2); // /8
    let w = waveform(&mut m, OC0B_UNO, 2048 * 4);
    // High from BOTTOM, low after compare match on the clock after TCNT == 128.
    let t: Vec<(u64, bool)> = w.iter().take(6).copied().collect();
    assert_eq!(
        t,
        [
            (2048, true),
            (2048 + 8 * 129, false),
            (4096, true),
            (4096 + 8 * 129, false),
            (6144, true),
            (6144 + 8 * 129, false)
        ]
    );
}

#[test]
fn fast_pwm_extremes() {
    let mut m = uno();
    set_output(&m, OC0B_UNO);
    m.cpu.write_data(r::OCR0B, 255);
    m.cpu.write_data(r::TCCR0A, 0x23);
    m.cpu.write_data(r::TCCR0B, 1);
    m.run_cycles(300).unwrap(); // past first BOTTOM
    let w = waveform(&mut m, OC0B_UNO, 1024);
    assert!(w.is_empty(), "OCR=255 is constantly high");
    assert!(m.with_pins(|p| p.read_pin(OC0B_UNO)));

    // Non-inverting with OCR=0: a one-clock spike per period.
    let mut m = uno();
    set_output(&m, OC0B_UNO);
    m.cpu.write_data(r::OCR0B, 0);
    m.cpu.write_data(r::TCCR0A, 0x23);
    m.cpu.write_data(r::TCCR0B, 2);
    m.run_cycles(8 * 260).unwrap();
    let w = waveform(&mut m, OC0B_UNO, 8 * 512);
    assert_eq!(w.len(), 4, "narrow spike each period");
    assert_eq!(w[1].0 - w[0].0, 8, "one timer clock high");
}

#[test]
fn fast_pwm_top_ocr0a_and_toggle() {
    let mut m = uno();
    set_output(&m, OC0A_UNO);
    m.cpu.write_data(r::OCR0A, 199);
    m.cpu.write_data(r::TCCR0A, 0x43); // COM0A toggle, WGM[1:0]=3
    m.cpu.write_data(r::TCCR0B, 0x08 | 1); // WGM02=1 (mode 7), /1
    let w = waveform(&mut m, OC0A_UNO, 200 * 4 + 2);
    let t: Vec<u64> = w.iter().map(|e| e.0).collect();
    assert_eq!(t, [200, 400, 600, 800]);
    // TOV set at TOP in mode 7.
    assert_eq!(m.cpu.read_data(r::TIFR0) & 1, 1);
}

#[test]
fn phase_correct_pwm() {
    let mut m = uno();
    set_output(&m, OC0B_UNO);
    m.cpu.write_data(r::OCR0B, 100);
    m.cpu.write_data(r::TCCR0A, 0x21); // COM0B non-inverting, phase correct TOP=0xFF
    m.cpu.write_data(r::TCCR0B, 2); // /8
    let w = waveform(&mut m, OC0B_UNO, 8 * 510 * 3);
    // Set leaving 100 on the way down (clock 411), clear leaving 100 on the way up 200
    // clocks later, period 2 * TOP = 510 clocks.
    assert_eq!(w[0], (8 * 411, true));
    assert_eq!(w[1], (8 * 611, false));
    assert_eq!(w[2], (8 * 921, true));
}

#[test]
fn phase_correct_tov_at_bottom_with_top_ocra() {
    let mut m = uno();
    m.cpu.write_data(r::OCR0A, 9);
    m.cpu.write_data(r::TCCR0A, 1);
    m.cpu.write_data(r::TCCR0B, 0x08 | 1); // mode 5, TOP=OCR0A=9, /1
    m.run_cycles(16).unwrap();
    assert_eq!(m.cpu.read_data(r::TIFR0) & 1, 0);
    m.run_cycles(2).unwrap(); // clock 18: back at BOTTOM
    assert_eq!(m.cpu.read_data(r::TIFR0) & 1, 1);
    assert_eq!(m.cpu.read_data(r::TCNT0), 0);
}

#[test]
fn com_toggle_clear_set_via_force_compare() {
    let mut m = uno();
    set_output(&m, OC0A_UNO);
    m.cpu.write_data(r::TCCR0A, 0xC0); // COM0A set on match
    m.cpu.write_data(r::TCCR0B, 0x80); // FOC0A, timer stopped
    assert!(m.with_pins(|p| p.read_pin(OC0A_UNO)));
    assert_eq!(m.cpu.read_data(r::TCCR0B), 0, "FOC reads as zero");
    m.cpu.write_data(r::TCCR0A, 0x80); // clear
    m.cpu.write_data(r::TCCR0B, 0x80);
    assert!(!m.with_pins(|p| p.read_pin(OC0A_UNO)));
    m.cpu.write_data(r::TCCR0A, 0x40); // toggle
    m.cpu.write_data(r::TCCR0B, 0x80);
    assert!(m.with_pins(|p| p.read_pin(OC0A_UNO)));
    m.cpu.write_data(r::TCCR0B, 0x80);
    assert!(!m.with_pins(|p| p.read_pin(OC0A_UNO)));
    assert_eq!(m.cpu.read_data(r::TIFR0), 0, "force sets no flag");
    // Normal port operation releases the pin.
    m.cpu.write_data(r::TCCR0A, 0);
    assert_eq!(
        m.with_pins(|p| p.pin(OC0A_UNO).unwrap().override_level),
        None
    );
}

#[test]
fn ocr_double_buffering_in_fast_pwm() {
    let mut m = uno();
    set_output(&m, OC0B_UNO);
    m.cpu.write_data(r::OCR0B, 200);
    m.cpu.write_data(r::TCCR0A, 0x23);
    m.cpu.write_data(r::TCCR0B, 2); // /8
    m.run_cycles(8 * (256 + 50)).unwrap(); // second period, TCNT = 50, pin high
    m.cpu.write_data(r::OCR0B, 10);
    assert_eq!(m.cpu.read_data(r::OCR0B), 10, "reads return the buffer");
    let w = waveform(&mut m, OC0B_UNO, 8 * 300);
    // Clock 306 now. This period still falls after old OCR (clock 256 + 201), the next
    // period uses the new value (rise at 512, fall at 512 + 11).
    assert_eq!(
        w,
        [
            (8 * (457 - 306), false),
            (8 * (512 - 306), true),
            (8 * (523 - 306), false)
        ]
    );
}

#[test]
fn tcnt_write_blocks_compare_match() {
    let mut m = uno();
    m.cpu.write_data(r::OCR0A, 50);
    m.cpu.write_data(r::TCCR0B, 1);
    m.cpu.write_data(r::TCNT0, 50);
    m.run_cycles(2).unwrap(); // first clock after the write
    assert_eq!(m.cpu.read_data(r::TIFR0) & 2, 0, "match blocked");
    let mut m = uno();
    m.cpu.write_data(r::OCR0A, 50);
    m.cpu.write_data(r::TCCR0B, 1);
    m.cpu.write_data(r::TCNT0, 48);
    m.run_cycles(2).unwrap();
    assert_eq!(m.cpu.read_data(r::TIFR0) & 2, 0);
    m.run_cycles(2).unwrap();
    assert_eq!(m.cpu.read_data(r::TIFR0) & 2, 2);
}

#[test]
fn prescaler_change_mid_run_and_psrsync() {
    let mut m = uno();
    m.cpu.write_data(r::TCCR0B, 2); // /8
    m.run_cycles(64).unwrap();
    assert_eq!(m.cpu.read_data(r::TCNT0), 8);
    m.cpu.write_data(r::TCCR0B, 3); // /64; free-running prescaler is at 64
    m.run_cycles(64).unwrap();
    assert_eq!(m.cpu.read_data(r::TCNT0), 9);
    m.cpu.write_data(r::GTCCR, 1); // PSRSYNC resets the prescaler and clears itself
    assert_eq!(m.cpu.read_data(r::GTCCR), 0);
    m.run_cycles(62).unwrap();
    assert_eq!(m.cpu.read_data(r::TCNT0), 9);
    m.run_cycles(2).unwrap();
    assert_eq!(m.cpu.read_data(r::TCNT0), 10);
    // Stopped timer keeps its count; T0 external clock is treated as stopped.
    m.cpu.write_data(r::TCCR0B, 6);
    m.run_cycles(1000).unwrap();
    assert_eq!(m.cpu.read_data(r::TCNT0), 10);
}

#[test]
fn arduino_millis_init_gives_976_overflows_per_second() {
    let mut m = uno();
    m.cpu.write_data(r::TCCR0A, 3); // fast PWM
    m.cpu.write_data(r::TCCR0B, 3); // /64
    m.cpu.write_data(r::TIMSK0, 1); // TOIE0
    m.run_cycles(16_000_000).unwrap();
    assert_eq!(count(&m), 976);
}

#[test]
fn timer2_fast_pwm_on_uno_and_mega_pins() {
    for (variant, pin_b, ovf) in [
        (Variant::Atmega328p, 3u8, r::VEC_TIMER2_OVF),
        (Variant::Atmega2560, 9u8, r2560::VEC_TIMER2_OVF),
    ] {
        let mut m = machine(variant, &[ovf]);
        set_output(&m, pin_b);
        m.cpu.write_data(r::OCR2B, 64);
        m.cpu.write_data(r::TCCR2A, 0x23);
        m.cpu.write_data(r::TCCR2B, 2); // /8
        m.cpu.write_data(r::TIMSK2, 1);
        let w = waveform(&mut m, pin_b, 2048 * 3);
        let t: Vec<(u64, bool)> = w.iter().take(4).copied().collect();
        assert_eq!(
            t,
            [
                (2048, true),
                (2048 + 8 * 65, false),
                (4096, true),
                (4096 + 8 * 65, false)
            ]
        );
        assert!(count(&m) >= 2, "overflow interrupts on {variant:?}");
        // Timer2 /32 table entry: 8 clocks of 32 cycles.
        m.cpu.write_data(r::TCCR2B, 3);
        m.cpu.write_data(r::TCNT2, 0);
        m.cpu.write_data(r::GTCCR, 1); // resets the (Timer0) prescaler phase only
        m.run_cycles(8 * 32).unwrap();
        assert_eq!(m.cpu.read_data(r::TCNT2), 8);
    }
}

#[test]
fn mega_timer0_pins_and_vectors() {
    let mut m = machine(Variant::Atmega2560, &[r2560::VEC_TIMER0_OVF]);
    set_output(&m, 13); // OC0A
    set_output(&m, 4); // OC0B
    m.cpu.write_data(r::OCR0A, 128);
    m.cpu.write_data(r::OCR0B, 64);
    m.cpu.write_data(r::TCCR0A, 0xA3);
    m.cpu.write_data(r::TCCR0B, 2);
    m.cpu.write_data(r::TIMSK0, 1);
    let a = waveform(&mut m, 13, 2048 * 2);
    assert_eq!(a[0], (2048, true));
    assert_eq!(a[1], (2048 + 8 * 129, false));
    let mut m2 = machine(Variant::Atmega2560, &[r2560::VEC_TIMER0_OVF]);
    set_output(&m2, 4);
    m2.cpu.write_data(r::OCR0B, 64);
    m2.cpu.write_data(r::TCCR0A, 0x23);
    m2.cpu.write_data(r::TCCR0B, 2);
    m2.cpu.write_data(r::TIMSK0, 1);
    let b = waveform(&mut m2, 4, 2048 * 2);
    assert_eq!(b[1], (2048 + 8 * 65, false));
    m2.run_cycles(2048 * 2).unwrap();
    assert!(count(&m2) >= 2);
}

#[test]
fn large_tick_spans_stay_exact() {
    use pinboard_core::mcu::{Ctx, IrqController, Peripheral, PinBus};
    let mut t = Timer8::timer0(Variant::Atmega328p);
    let mut irq = IrqController::new();
    let mut pins = PinBus::new(70);
    let mut ctx = Ctx {
        irq: &mut irq,
        pins: &mut pins,
    };
    t.write(r::OCR0A, 10, 0, &mut ctx);
    t.write(r::TCCR0B, 1, 0, &mut ctx);
    t.tick(1_000_000, &mut ctx);
    // 1_000_000 mod 256 = 64 timer clocks into the period.
    assert_eq!(t.read(r::TCNT0, 0, &mut ctx), 64);
    assert_eq!(t.read(r::TIFR0, 0, &mut ctx), 7);
}

#[test]
fn never_panics_on_any_register_value() {
    let mut m = machine(Variant::Atmega2560, &[13, 14, 15, 21, 22, 23]);
    let addrs = [
        r::TCCR0A,
        r::TCCR0B,
        r::TCNT0,
        r::OCR0A,
        r::OCR0B,
        r::TIMSK0,
        r::TIFR0,
        r::GTCCR,
        r::TCCR2A,
        r::TCCR2B,
        r::TCNT2,
        r::OCR2A,
        r::OCR2B,
        r::TIMSK2,
        r::TIFR2,
        r::ASSR,
    ];
    let mut x: u32 = 12345;
    for _ in 0..20000 {
        x = x.wrapping_mul(1664525).wrapping_add(1013904223);
        let a = addrs[(x >> 24) as usize % addrs.len()];
        m.cpu.write_data(a, (x >> 8) as u8);
        m.run_cycles(((x >> 16) % 600) as u64).unwrap();
        let _ = m.cpu.read_data(a);
    }
}
