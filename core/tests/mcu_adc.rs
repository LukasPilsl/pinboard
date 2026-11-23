use pinboard_core::cpu::{Cpu, McuConfig};
use pinboard_core::mcu::adc::{Adc, AdcVariant};
use pinboard_core::mcu::regmap_atmega2560 as r2560;
use pinboard_core::mcu::regmap_atmega328p as r328;
use pinboard_core::mcu::{Ctx, IrqController, Mcu, Peripheral, PinBus};

const ADCL: u16 = r328::ADCL;
const ADCH: u16 = r328::ADCH;
const ADCSRA: u16 = r328::ADCSRA;
const ADCSRB: u16 = r328::ADCSRB;
const ADMUX: u16 = r328::ADMUX;

const ADEN: u8 = 1 << 7;
const ADSC: u8 = 1 << 6;
const ADATE: u8 = 1 << 5;
const ADIF: u8 = 1 << 4;
const ADIE: u8 = 1 << 3;
const ADLAR: u8 = 1 << 5;
const REFS_AREF: u8 = 0x00;
const REFS_AVCC: u8 = 0x40;
const REFS_INTERNAL: u8 = 0xC0;

/// Prescaler select bits for division factor `p` (ADPS=0 and 1 both divide by 2).
fn adps_for(p: u32) -> u8 {
    match p {
        2 => 1,
        4 => 2,
        8 => 3,
        16 => 4,
        32 => 5,
        64 => 6,
        128 => 7,
        _ => panic!("no ADPS for {p}"),
    }
}

/// Drives an `Adc` directly, one CPU cycle per `tick(1)`. Register writes are instantaneous
/// (zero cycles) and take effect as the end of the instruction, as `Mcu` applies them.
struct Rig {
    adc: Adc,
    irq: IrqController,
    pins: PinBus,
    vector: u8,
}

impl Rig {
    fn new(variant: AdcVariant) -> Rig {
        Rig::with_refs(variant, 5.0, 5.0)
    }

    fn with_refs(variant: AdcVariant, aref: f32, avcc: f32) -> Rig {
        let vector = match variant {
            AdcVariant::Atmega328p => r328::VEC_ADC,
            AdcVariant::Atmega2560 => r2560::VEC_ADC,
        };
        Rig {
            adc: Adc::new(variant, aref, avcc),
            irq: IrqController::new(),
            pins: PinBus::new(70),
            vector,
        }
    }

    fn wr(&mut self, addr: u16, value: u8) {
        let mut ctx = Ctx {
            irq: &mut self.irq,
            pins: &mut self.pins,
        };
        self.adc.write(addr, value, 0, &mut ctx);
        self.adc.tick(0, &mut ctx);
    }

    fn rd(&mut self, addr: u16) -> u8 {
        let mut ctx = Ctx {
            irq: &mut self.irq,
            pins: &mut self.pins,
        };
        self.adc.read(addr, 0, &mut ctx)
    }

    fn cycle(&mut self) {
        let mut ctx = Ctx {
            irq: &mut self.irq,
            pins: &mut self.pins,
        };
        self.adc.tick(1, &mut ctx);
    }

    fn cycles(&mut self, n: u32) {
        for _ in 0..n {
            self.cycle();
        }
    }

    fn adif(&mut self) -> bool {
        self.rd(ADCSRA) & ADIF != 0
    }

    /// Number of cycles until ADIF reads as set (1 = set after the first cycle).
    fn cycles_until_adif(&mut self, limit: u32) -> u32 {
        for n in 1..=limit {
            self.cycle();
            if self.adif() {
                return n;
            }
        }
        panic!("ADIF not set within {limit} cycles");
    }

    /// Clear ADIF by writing 1 to it, leaving every other bit alone (ADSC written as 0).
    fn clear_adif(&mut self) {
        let v = (self.rd(ADCSRA) & !ADSC) | ADIF;
        self.wr(ADCSRA, v);
    }

    /// 10-bit right-adjusted result, read in ADCL-then-ADCH order.
    fn result(&mut self) -> u16 {
        let lo = self.rd(ADCL) as u16;
        let hi = self.rd(ADCH) as u16;
        ((hi & 0x03) << 8) | lo
    }

    /// Single conversion on `admux` with prescaler `adps` (ADEN and ADSC written together,
    /// so the first conversion after enable). Returns the result and clears ADIF.
    fn convert(&mut self, admux: u8, adps: u8) -> u16 {
        self.wr(ADMUX, admux);
        self.wr(ADCSRA, ADEN | ADSC | adps);
        self.cycles_until_adif(2000);
        let r = self.result();
        self.clear_adif();
        r
    }

    /// Acts as the CPU taking the pending interrupt, if any.
    fn take_interrupt(&mut self) -> Option<u8> {
        let v = self.irq.acknowledge()?;
        let mut ctx = Ctx {
            irq: &mut self.irq,
            pins: &mut self.pins,
        };
        self.adc.on_irq_ack(v, &mut ctx);
        Some(v)
    }
}

#[test]
fn zero_volts_reads_zero() {
    let mut r = Rig::new(AdcVariant::Atmega328p);
    r.pins.set_external_analog(14, 0.0);
    assert_eq!(r.convert(REFS_AVCC, adps_for(2)), 0);
}

#[test]
fn full_scale_and_half_scale_with_avcc_reference() {
    let mut r = Rig::new(AdcVariant::Atmega328p);
    r.pins.set_external_analog(14, 5.0);
    assert_eq!(r.convert(REFS_AVCC, adps_for(2)), 1023, "Vref reads 1023");
    r.pins.set_external_analog(14, 2.5);
    assert_eq!(r.convert(REFS_AVCC, adps_for(2)), 512, "2.5 V reads 512");
    r.pins.set_external_analog(14, 6.0);
    assert_eq!(r.convert(REFS_AVCC, adps_for(2)), 1023, "over-range clamps");
    r.pins.set_external_analog(14, -1.0);
    assert_eq!(r.convert(REFS_AVCC, adps_for(2)), 0, "negative clamps");
}

#[test]
fn conversion_truncates_instead_of_rounding() {
    // ADC = Vin * 1024 / Vref, truncated (AVCC = AREF = 5 V).
    let mut r = Rig::new(AdcVariant::Atmega328p);
    // 1.5 LSB: rounding would give 2, truncation gives 1.
    r.pins.set_external_analog(14, 1.5 * 5.0 / 1024.0);
    assert_eq!(
        r.convert(REFS_AVCC, adps_for(2)),
        1,
        "1.5 LSB truncates to 1"
    );
    // 1022.65 LSB: rounding would give 1023, truncation gives 1022.
    r.pins.set_external_analog(14, 4.9936);
    assert_eq!(
        r.convert(REFS_AVCC, adps_for(2)),
        1022,
        "4.9936 V reads 1022"
    );
    r.pins.set_external_analog(14, 2.5);
    assert_eq!(r.convert(REFS_AVCC, adps_for(2)), 512, "2.5 V reads 512");
    r.pins.set_external_analog(14, 0.0);
    assert_eq!(r.convert(REFS_AVCC, adps_for(2)), 0, "0 V reads 0");
    r.pins.set_external_analog(14, 5.0);
    assert_eq!(r.convert(REFS_AVCC, adps_for(2)), 1023, "5 V reads 1023");
}

#[test]
fn reference_selection() {
    // AREF = 2.0 V (constructor), AVCC = 3.3 V.
    let mut r = Rig::with_refs(AdcVariant::Atmega328p, 2.0, 3.3);
    r.pins.set_external_analog(14, 1.0);
    assert_eq!(r.convert(REFS_AREF, adps_for(2)), 512, "AREF");
    r.pins.set_external_analog(14, 1.65);
    assert_eq!(r.convert(REFS_AVCC, adps_for(2)), 512, "AVCC");

    // 328P internal 1.1 V.
    r.pins.set_external_analog(14, 0.55);
    assert_eq!(r.convert(REFS_INTERNAL, adps_for(2)), 512, "328P 1.1 V");
    r.pins.set_external_analog(14, 1.1);
    assert_eq!(
        r.convert(REFS_INTERNAL, adps_for(2)),
        1023,
        "328P 1.1 V full scale"
    );
}

#[test]
fn mega_internal_references() {
    let mut r = Rig::new(AdcVariant::Atmega2560);
    r.pins.set_external_analog(54, 1.28);
    assert_eq!(
        r.convert(REFS_INTERNAL, adps_for(2)),
        512,
        "2560 REFS=11 is 2.56 V"
    );
    r.pins.set_external_analog(54, 0.55);
    assert_eq!(r.convert(0x80, adps_for(2)), 512, "2560 REFS=10 is 1.1 V");
}

#[test]
fn adlar_left_adjusts_result() {
    let mut r = Rig::new(AdcVariant::Atmega328p);
    r.pins.set_external_analog(14, 2.5);
    r.wr(ADMUX, REFS_AVCC | ADLAR);
    r.wr(ADCSRA, ADEN | ADSC | adps_for(2));
    r.cycles_until_adif(2000);
    // ADCL first, then ADCH (the ADCH read releases the ADCL lock).
    assert_eq!(r.rd(ADCL), 0x00, "512 left adjusted low byte");
    assert_eq!(r.rd(ADCH), 0x80, "512 left adjusted high byte");
    r.clear_adif();

    r.pins.set_external_analog(14, 5.0);
    r.wr(ADMUX, REFS_AVCC | ADLAR);
    r.wr(ADCSRA, ADEN | ADSC | adps_for(2));
    r.cycles_until_adif(2000);
    assert_eq!(r.rd(ADCL), 0xC0, "1023 left adjusted low byte");
    assert_eq!(r.rd(ADCH), 0xFF, "1023 left adjusted high byte");
    r.clear_adif();
    // Right adjusted again: ADCH holds bits 9:8 only.
    r.wr(ADMUX, REFS_AVCC);
    assert_eq!(r.rd(ADCL), 0xFF);
    assert_eq!(r.rd(ADCH), 0x03);
}

#[test]
fn internal_channels_328p() {
    let mut r = Rig::new(AdcVariant::Atmega328p);
    // Temperature sensor (channel 8) with the 1.1 V reference: 0x160 at +25 C.
    assert_eq!(r.convert(REFS_INTERNAL | 0x08, adps_for(2)), 0x160);
    // Bandgap (channel 14): 1.1 V against AVCC 5.0 V = 225.28 counts.
    assert_eq!(r.convert(REFS_AVCC | 0x0E, adps_for(2)), 225);
    // Ground (channel 15).
    r.pins.set_external_analog(14, 5.0);
    assert_eq!(r.convert(REFS_AVCC | 0x0F, adps_for(2)), 0);
}

#[test]
fn channels_map_to_arduino_pins_328p() {
    let mut r = Rig::new(AdcVariant::Atmega328p);
    for ch in 0..=5u8 {
        for p in 14..=19 {
            r.pins.set_external_analog(p, 0.0);
        }
        r.pins.set_external_analog(14 + ch, 2.5);
        assert_eq!(r.convert(REFS_AVCC | ch, adps_for(2)), 512, "channel {ch}");
    }
}

#[test]
fn mega_channels_map_to_pins_54_to_69() {
    let mut r = Rig::new(AdcVariant::Atmega2560);
    for ch in 0..16u8 {
        for p in 54..70 {
            r.pins.set_external_analog(p, 0.0);
        }
        r.pins.set_external_analog(54 + ch, 2.5);
        // MUX5 lives in ADCSRB bit 3; MUX4:0 in ADMUX.
        let (mux5, low) = if ch >= 8 { (0x08, ch - 8) } else { (0x00, ch) };
        r.wr(ADCSRB, mux5);
        assert_eq!(
            r.convert(REFS_AVCC | low, adps_for(2)),
            512,
            "A{ch} = pin {}",
            54 + ch
        );
    }
    // A8 is pin 62 and selecting ADC8 must not read the neighbouring pin.
    r.wr(ADCSRB, 0x08);
    r.pins.set_external_analog(61, 0.0);
    r.pins.set_external_analog(62, 5.0);
    r.pins.set_external_analog(63, 0.0);
    assert_eq!(r.convert(REFS_AVCC, adps_for(2)), 1023);
}

#[test]
fn mega_internal_channels() {
    let mut r = Rig::new(AdcVariant::Atmega2560);
    // Bandgap 1.1 V (MUX=0x1E) against the 2.56 V internal reference.
    // 1.1 V / 2.56 V * 1024 = 440 exactly; the f32 quotient lands on 440.0.
    assert_eq!(r.convert(REFS_INTERNAL | 0x1E, adps_for(2)), 440);
    assert_eq!(r.convert(REFS_INTERNAL | 0x1F, adps_for(2)), 0, "GND");
}

#[test]
fn prescaler_first_and_normal_conversion_times() {
    for adps in 0..=7u8 {
        let p = if adps <= 1 { 2 } else { 1u32 << adps };
        let mut r = Rig::new(AdcVariant::Atmega328p);
        r.pins.set_external_analog(14, 2.5);
        r.wr(ADMUX, REFS_AVCC);
        r.wr(ADCSRA, ADEN | ADSC | adps);
        // First conversion after enable: first ADC clock edge, then 25 clocks.
        assert_eq!(
            r.cycles_until_adif(5000),
            26 * p,
            "first conversion, ADPS={adps}"
        );
        assert_eq!(r.result(), 512);
        r.clear_adif();
        // Normal conversion started on an edge (the completion edge): 13 clocks after the
        // next edge.
        r.wr(ADCSRA, ADEN | ADSC | adps);
        assert_eq!(
            r.cycles_until_adif(5000),
            14 * p,
            "normal conversion, ADPS={adps}"
        );
    }
}

#[test]
fn sample_and_hold_at_one_and_a_half_clocks() {
    let p = 4;
    // Changing the pin before the sample point is seen; after it, not.
    for (change_after, expected) in [(9u32, 1023u16), (10, 512)] {
        let mut r = Rig::new(AdcVariant::Atmega328p);
        r.pins.set_external_analog(14, 2.5);
        r.convert(REFS_AVCC, adps_for(p)); // align on the completion edge
        r.wr(ADCSRA, ADEN | ADSC | adps_for(p));
        // Start edge at cycle p, sample at 1.5 clocks after it: cycle p + 6 = 10.
        r.cycles(change_after);
        r.pins.set_external_analog(14, 5.0);
        r.cycles_until_adif(5000);
        assert_eq!(
            r.result(),
            expected,
            "pin changed after cycle {change_after}"
        );
    }
}

#[test]
fn channel_is_latched_at_conversion_start() {
    let mut r = Rig::new(AdcVariant::Atmega328p);
    r.pins.set_external_analog(14, 2.5);
    r.pins.set_external_analog(15, 5.0);
    r.wr(ADMUX, REFS_AVCC);
    r.wr(ADCSRA, ADEN | ADSC | adps_for(2));
    r.cycles(3); // start edge at cycle 2
    r.wr(ADMUX, REFS_AVCC | 1);
    r.cycles_until_adif(5000);
    assert_eq!(r.result(), 512, "still channel 0");
}

#[test]
fn free_running_restarts_every_13_clocks() {
    let p = 4;
    let mut r = Rig::new(AdcVariant::Atmega328p);
    r.pins.set_external_analog(14, 2.5);
    r.wr(ADMUX, REFS_AVCC);
    r.wr(ADCSRB, 0x00); // ADTS = free running
    r.wr(ADCSRA, ADEN | ADATE | ADSC | adps_for(p));
    assert_eq!(r.cycles_until_adif(5000), 26 * p, "first conversion");
    for _ in 0..3 {
        r.clear_adif();
        assert!(
            r.rd(ADCSRA) & ADSC != 0,
            "ADSC stays set while free running"
        );
        assert_eq!(r.cycles_until_adif(5000), 13 * p);
    }
}

#[test]
fn auto_trigger_without_adsc_does_nothing_and_other_sources_are_single() {
    let mut r = Rig::new(AdcVariant::Atmega328p);
    r.wr(ADCSRA, ADEN | ADATE | adps_for(2));
    r.cycles(300);
    assert!(!r.adif());
    assert_eq!(r.rd(ADCSRA) & ADSC, 0);

    // ADTS != 0 is not modelled as a trigger: one conversion per ADSC write.
    r.wr(ADCSRB, 0x01);
    r.wr(ADCSRA, ADEN | ADATE | ADSC | adps_for(2));
    r.cycles_until_adif(5000);
    r.clear_adif();
    r.cycles(300);
    assert!(!r.adif());
    assert_eq!(r.rd(ADCSRA) & ADSC, 0);
}

#[test]
fn adsc_reads_one_until_done_and_disable_aborts() {
    let mut r = Rig::new(AdcVariant::Atmega328p);
    r.wr(ADMUX, REFS_AVCC);
    r.wr(ADCSRA, ADEN | ADSC | adps_for(2));
    assert!(r.rd(ADCSRA) & ADSC != 0, "busy right after the write");
    r.cycles(5);
    assert!(r.rd(ADCSRA) & ADSC != 0);
    r.cycles_until_adif(5000);
    assert_eq!(r.rd(ADCSRA) & ADSC, 0, "cleared on completion");

    // Start again, then disable: the conversion is aborted without ADIF.
    r.clear_adif();
    r.wr(ADCSRA, ADEN | ADSC | adps_for(2));
    r.cycles(5);
    r.wr(ADCSRA, adps_for(2));
    assert_eq!(r.rd(ADCSRA) & ADSC, 0);
    r.cycles(300);
    assert!(!r.adif());
}

#[test]
fn interrupt_raised_only_with_flag_and_enable() {
    let mut r = Rig::new(AdcVariant::Atmega328p);
    let v = r.vector;
    r.pins.set_external_analog(14, 2.5);
    r.wr(ADMUX, REFS_AVCC);

    // ADIE clear: flag set, no interrupt.
    r.wr(ADCSRA, ADEN | ADSC | adps_for(2));
    r.cycles_until_adif(5000);
    assert!(!r.irq.is_pending(v));

    // Enabling ADIE with the flag set raises the vector.
    r.wr(ADCSRA, ADEN | ADIE | adps_for(2));
    assert!(r.irq.is_pending(v));
    // Disabling ADIE drops it again while the flag stays.
    r.wr(ADCSRA, ADEN | adps_for(2));
    assert!(!r.irq.is_pending(v));
    assert!(r.adif());
    r.wr(ADCSRA, ADEN | ADIE | adps_for(2));
    assert!(r.irq.is_pending(v));

    // The CPU takes the vector: flag cleared by hardware, pending bit gone.
    assert_eq!(r.take_interrupt(), Some(v));
    assert!(!r.adif());
    assert!(!r.irq.is_pending(v));
}

#[test]
fn interrupt_cleared_by_writing_one_to_adif() {
    let mut r = Rig::new(AdcVariant::Atmega2560);
    let v = r.vector;
    assert_eq!(v, r2560::VEC_ADC);
    r.wr(ADMUX, REFS_AVCC);
    r.wr(ADCSRA, ADEN | ADIE | ADSC | adps_for(2));
    r.cycles_until_adif(5000);
    assert!(r.irq.is_pending(v));
    r.wr(ADCSRA, ADEN | ADIE | ADIF | adps_for(2));
    assert!(!r.adif());
    assert!(!r.irq.is_pending(v));
}

#[test]
fn free_running_interrupt_fires_once_per_completion_until_acked() {
    let mut r = Rig::new(AdcVariant::Atmega328p);
    let v = r.vector;
    r.wr(ADMUX, REFS_AVCC);
    r.wr(ADCSRA, ADEN | ADIE | ADATE | ADSC | adps_for(2));
    r.cycles_until_adif(5000);
    assert_eq!(r.take_interrupt(), Some(v));
    // The next conversion completes 13 clocks later and raises again.
    assert_eq!(r.cycles_until_adif(5000), 13 * 2);
    assert!(r.irq.is_pending(v));
}

#[test]
fn adcl_read_locks_adch_until_adch_read() {
    let mut r = Rig::new(AdcVariant::Atmega328p);
    r.pins.set_external_analog(14, 5.0);
    assert_eq!(r.convert(REFS_AVCC, adps_for(2)), 1023);

    // Second conversion reads 0 V; ADCL is read before it completes.
    r.pins.set_external_analog(14, 0.0);
    r.wr(ADCSRA, ADEN | ADSC | adps_for(2));
    r.cycles(3);
    assert_eq!(r.rd(ADCL), 0xFF, "old low byte, locks");
    r.cycles_until_adif(5000);
    assert_eq!(r.rd(ADCH), 0x03, "ADCH still holds the locked result");
    assert_eq!(
        r.rd(ADCL),
        0x00,
        "after ADCH read the new result is visible"
    );
    assert_eq!(r.rd(ADCH), 0x00);
}

#[test]
fn adch_only_read_is_fine_without_lock() {
    let mut r = Rig::new(AdcVariant::Atmega328p);
    r.pins.set_external_analog(14, 2.5);
    r.wr(ADMUX, REFS_AVCC | ADLAR);
    r.wr(ADCSRA, ADEN | ADSC | adps_for(2));
    r.cycles_until_adif(5000);
    assert_eq!(r.rd(ADCH), 0x80);
}

#[test]
fn mcu_takes_adc_interrupt_end_to_end() {
    // SEI; LDI r16, ADEN|ADIE|ADSC|ADPS=2; STS ADCSRA, r16; RJMP self. RETI at vector 21.
    const NOP: u16 = 0x0000;
    const SEI: u16 = 0x9478;
    const RETI: u16 = 0x9518;
    const RJMP_SELF: u16 = 0xCFFF;
    const STS_R16: u16 = 0x9300;
    let ldi_r16 = |k: u8| 0xE000 | ((k as u16 & 0xF0) << 4) | (k as u16 & 0x0F);
    let ctrl = ADEN | ADIE | ADSC | 0x02;
    let prog = [SEI, ldi_r16(ctrl), STS_R16, ADCSRA, RJMP_SELF];

    let mut cpu = Cpu::from_config(McuConfig::atmega328p());
    cpu.flash[..prog.len()].copy_from_slice(&prog);
    let vector = r328::VEC_ADC as usize;
    cpu.flash[vector * 2] = RETI;
    for w in cpu.flash[prog.len()..vector * 2].iter_mut() {
        *w = NOP;
    }
    let mut m = Mcu::new(
        cpu,
        vec![Box::new(Adc::new(AdcVariant::Atmega328p, 5.0, 5.0))],
    )
    .unwrap();
    m.with_pins(|p| p.set_external_analog(14, 2.5));

    let isr_pc = (vector * 2) as u32;
    let mut entries = 0;
    for _ in 0..300 {
        if m.cpu.pc == isr_pc {
            entries += 1;
        }
        m.step().unwrap();
    }
    assert_eq!(entries, 1, "ADC vector taken exactly once");
    assert!(!m.with_irq(|i| i.is_pending(r328::VEC_ADC)));
}

#[test]
fn arbitrary_register_values_never_panic() {
    for variant in [AdcVariant::Atmega328p, AdcVariant::Atmega2560] {
        let mut r = Rig::new(variant);
        for pin in 14..70 {
            r.pins.set_external_analog(pin, 3.3);
        }
        for v in 0..=255u8 {
            r.wr(ADMUX, v);
            r.wr(ADCSRB, v.rotate_left(3));
            r.wr(ADCSRA, v);
            r.cycles(300);
            let _ = r.result();
            r.wr(ADCSRA, v ^ 0x5A);
            r.wr(ADMUX, v.wrapping_mul(3));
            r.cycles(40);
            r.wr(ADCSRA, ADEN | ADSC | ADATE | ADIE | (v & 0x07));
            r.cycles(120);
            let _ = r.take_interrupt();
            r.wr(ADCSRA, ADEN | ADIF | (v & 0x07));
        }
    }
}
