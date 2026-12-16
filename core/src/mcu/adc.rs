//! ADC peripheral for ATmega328P and ATmega2560 (behaviour-level, cycle-accurate timing).
//!
//! Timing (datasheet 328P 23.4, 2560 26.x): the prescaler runs while ADEN is set and produces an
//! ADC clock edge every `prescale` CPU cycles (ADPS 0 and 1 both divide by 2). A conversion
//! starts on the first ADC clock edge after ADSC is written, takes 13 ADC clocks (25 for the first
//! conversion after ADEN) and samples the input 1.5 clocks (13.5 for the first) after its start.
//! Free-running mode (ADATE with ADTS = 0) restarts on the completion edge.
//!
//! Register writes take effect after the cycles of the instruction that made them:
//! `tick` first simulates the instruction's cycles with the old state, then applies the new one.
//!
//! Not modelled: differential and gain inputs (2560 MUX codes 0x08..=0x1D read as 0 V), auto
//! trigger sources other than free running, DIDRx, PRADC and the noise canceller.

use super::bus::{Ctx, Peripheral, PinBus};
use super::irq::IrqController;
use super::regmap_atmega2560 as r2560;
use super::regmap_atmega328p as r328;
use std::ops::RangeInclusive;

const ADCL: u16 = r328::ADCL;
const ADCH: u16 = r328::ADCH;
const ADCSRA: u16 = r328::ADCSRA;
const ADCSRB: u16 = r328::ADCSRB;
const ADMUX: u16 = r328::ADMUX;

// Both chips place the ADC registers at the same data addresses.
const _: () = assert!(
    r328::ADCL == r2560::ADCL
        && r328::ADCH == r2560::ADCH
        && r328::ADCSRA == r2560::ADCSRA
        && r328::ADCSRB == r2560::ADCSRB
        && r328::ADMUX == r2560::ADMUX
);

const ADEN: u8 = 1 << 7;
const ADSC: u8 = 1 << 6;
const ADATE: u8 = 1 << 5;
const ADIF: u8 = 1 << 4;
const ADIE: u8 = 1 << 3;
const ADPS_MASK: u8 = 0x07;
/// Writable ADCSRA bits (ADSC and ADIF are handled separately).
const ADCSRA_RW: u8 = ADEN | ADATE | ADIE | ADPS_MASK;
const ADLAR: u8 = 1 << 5;
const ADTS_MASK: u8 = 0x07;
const MUX5: u8 = 1 << 3;

const ADCSRB_MASK_328P: u8 = 0x47; // ACME, ADTS2:0
const ADCSRB_MASK_2560: u8 = 0x4F; // ACME, MUX5, ADTS2:0
const ADMUX_MASK_328P: u8 = 0xEF; // bit 4 is reserved
const ADMUX_MASK_2560: u8 = 0xFF;

const VBG_VOLTS: f32 = 1.1;
/// Temperature sensor code at +25 C with the 1.1 V reference (datasheet table, typical).
const TEMP_25C_CODE: f32 = 0x160 as f32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdcVariant {
    Atmega328p,
    Atmega2560,
}

/// Where a conversion's input comes from (latched when the conversion starts).
#[derive(Debug, Clone, Copy, PartialEq)]
enum Input {
    /// Arduino digital pin index; voltage read from `PinBus::read_analog` at sample time.
    Pin(u8),
    /// Fixed internal voltage (bandgap, ground, temperature sensor).
    Volts(f32),
}

#[derive(Debug)]
pub struct Adc {
    variant: AdcVariant,
    aref: f32,
    avcc: f32,
    addrs: [RangeInclusive<u16>; 1],

    // Software-visible registers.
    admux: u8,
    /// ADEN, ADATE, ADIE, ADPS2:0 (ADSC is derived, ADIF is `adif`).
    adcsra: u8,
    adif: bool,
    adcsrb: u8,
    /// Last committed 10-bit result (right-adjusted).
    data: u16,
    /// Result completed while ADCL is locked; committed on the ADCH read.
    hold: Option<u16>,
    adcl_locked: bool,

    // Timing engine. `enabled` and `start_request` lag the registers by one `apply_writes`.
    enabled: bool,
    /// CPU cycles since the last ADC clock edge (0..prescale).
    phase: u32,
    /// ADSC written by the instruction that just ran.
    start_request: bool,
    /// Waiting for the next ADC clock edge to start a conversion.
    start_pending: bool,
    converting: bool,
    /// The next conversion is the first one after enable (25 clocks, sample at 13.5).
    first: bool,
    /// CPU cycles since the start edge of the running conversion.
    elapsed: u32,
    conv_len: u32,
    sample_at: u32,
    input: Input,
    vref: f32,
    sampled: u16,
}

impl Adc {
    /// `aref` and `avcc` are the external reference voltages in volts (the Arduino defaults
    /// are 5.0 V for both). The internal references are fixed by the chip.
    // One address range by design: `addresses()` returns a list of ranges.
    #[allow(clippy::single_range_in_vec_init)]
    pub fn new(variant: AdcVariant, aref: f32, avcc: f32) -> Adc {
        Adc {
            variant,
            aref,
            avcc,
            addrs: [ADCL..=ADMUX],
            admux: 0,
            adcsra: 0,
            adif: false,
            adcsrb: 0,
            data: 0,
            hold: None,
            adcl_locked: false,
            enabled: false,
            phase: 0,
            start_request: false,
            start_pending: false,
            converting: false,
            first: false,
            elapsed: 0,
            conv_len: 0,
            sample_at: 0,
            input: Input::Volts(0.0),
            vref: aref,
            sampled: 0,
        }
    }

    fn vector(&self) -> u8 {
        match self.variant {
            AdcVariant::Atmega328p => r328::VEC_ADC,
            AdcVariant::Atmega2560 => r2560::VEC_ADC,
        }
    }

    fn adcsrb_mask(&self) -> u8 {
        match self.variant {
            AdcVariant::Atmega328p => ADCSRB_MASK_328P,
            AdcVariant::Atmega2560 => ADCSRB_MASK_2560,
        }
    }

    fn admux_mask(&self) -> u8 {
        match self.variant {
            AdcVariant::Atmega328p => ADMUX_MASK_328P,
            AdcVariant::Atmega2560 => ADMUX_MASK_2560,
        }
    }

    /// Full MUX value (6 bits on the 2560, 4 bits on the 328P).
    fn mux(&self) -> u8 {
        match self.variant {
            AdcVariant::Atmega328p => self.admux & 0x0F,
            AdcVariant::Atmega2560 => {
                let mux5 = if self.adcsrb & MUX5 != 0 { 1 << 5 } else { 0 };
                mux5 | (self.admux & 0x1F)
            }
        }
    }

    /// Reference voltage selected by REFS1:0.
    fn reference(&self) -> f32 {
        let refs = (self.admux >> 6) & 0x03;
        match (self.variant, refs) {
            (_, 0b01) => self.avcc,
            (AdcVariant::Atmega328p, 0b11) => VBG_VOLTS,
            (AdcVariant::Atmega2560, 0b10) => VBG_VOLTS,
            (AdcVariant::Atmega2560, 0b11) => 2.56,
            // AREF; 328P REFS=10 is reserved and treated as AREF.
            _ => self.aref,
        }
    }

    fn prescale(&self) -> u32 {
        // ADPS 0 and 1 both divide by 2.
        1u32 << (self.adcsra & ADPS_MASK).max(1)
    }

    fn free_running(&self) -> bool {
        self.adcsra & ADATE != 0 && self.adcsrb & ADTS_MASK == 0
    }

    fn adsc_busy(&self) -> bool {
        self.adcsra & ADEN != 0 && (self.converting || self.start_pending || self.start_request)
    }

    fn adcsra_value(&self) -> u8 {
        let mut v = self.adcsra;
        if self.adsc_busy() {
            v |= ADSC;
        }
        if self.adif {
            v |= ADIF;
        }
        v
    }

    fn sync_irq(&self, ctx: &mut Ctx) {
        let vector = self.vector();
        if self.adif && self.adcsra & ADIE != 0 {
            ctx.irq.raise(vector);
        } else {
            ctx.irq.clear(vector);
        }
    }

    fn write_adcsra(&mut self, value: u8, ctx: &mut Ctx) {
        self.adcsra = value & ADCSRA_RW;
        if value & ADIF != 0 {
            self.adif = false;
        }
        if self.adcsra & ADEN != 0 {
            if value & ADSC != 0 {
                self.start_request = true;
            }
        } else {
            self.start_request = false;
        }
        self.sync_irq(ctx);
    }

    /// Apply register-driven state changes at the end of an instruction.
    fn apply_writes(&mut self) {
        let aden = self.adcsra & ADEN != 0;
        if aden != self.enabled {
            self.enabled = aden;
            self.phase = 0;
            if aden {
                self.first = true;
            } else {
                self.converting = false;
                self.start_pending = false;
            }
        }
        let requested = std::mem::take(&mut self.start_request);
        if requested && self.enabled && !self.converting && !self.start_pending {
            self.start_pending = true;
        }
    }

    /// Enabled with no conversion running or requested: ticking only advances the prescaler
    /// phase, which is always below the prescale value after a tick.
    fn is_idle(&self) -> bool {
        self.enabled
            && self.adcsra & ADEN != 0
            && !self.converting
            && !self.start_pending
            && !self.start_request
            && self.phase < self.prescale()
    }

    /// Advance the ADC by one CPU cycle.
    fn cycle(&mut self, ctx: &mut Ctx) {
        if !self.enabled {
            self.phase = 0;
            return;
        }
        let prescale = self.prescale();
        self.phase += 1;
        let edge = self.phase >= prescale;
        if edge {
            self.phase = 0;
        }
        if self.converting {
            self.elapsed += 1;
            if self.elapsed == self.sample_at {
                let vin = match self.input {
                    Input::Pin(pin) => ctx.pins.read_analog(pin),
                    Input::Volts(v) => v,
                };
                self.sampled = to_code(vin, self.vref);
            }
            if self.elapsed == self.conv_len {
                self.complete(ctx);
            }
        }
        if edge && self.start_pending && !self.converting {
            self.start_conversion(prescale);
        }
    }

    fn start_conversion(&mut self, prescale: u32) {
        self.start_pending = false;
        self.converting = true;
        self.elapsed = 0;
        let (len, sample_at) = if self.first {
            (25 * prescale, 27 * prescale / 2)
        } else {
            (13 * prescale, 3 * prescale / 2)
        };
        self.first = false;
        self.conv_len = len;
        self.sample_at = sample_at;
        self.input = decode(self.variant, self.mux());
        self.vref = self.reference();
    }

    fn complete(&mut self, ctx: &mut Ctx) {
        self.converting = false;
        if self.adcl_locked {
            self.hold = Some(self.sampled);
        } else {
            self.data = self.sampled;
        }
        self.adif = true;
        if self.free_running() {
            // Restarts on this completion edge (the length is a whole number of ADC clocks).
            self.start_pending = true;
        }
        self.sync_irq(ctx);
    }
}

/// Map an ADC input selection to its source.
fn decode(variant: AdcVariant, mux: u8) -> Input {
    match variant {
        AdcVariant::Atmega328p => match mux {
            0..=5 => Input::Pin(14 + mux),
            // ADC6 and ADC7 exist on the die only; Nano-style A6/A7 indices.
            6 => Input::Pin(20),
            7 => Input::Pin(21),
            8 => Input::Volts(TEMP_25C_CODE * VBG_VOLTS / 1024.0),
            0x0E => Input::Volts(VBG_VOLTS),
            0x0F => Input::Volts(0.0),
            _ => Input::Volts(0.0),
        },
        AdcVariant::Atmega2560 => match mux {
            // ADC0..ADC7 -> A0..A7 (digital 54..61).
            0..=7 => Input::Pin(54 + mux),
            // ADC8..ADC15 (MUX5 set) -> A8..A15 (digital 62..69).
            0x20..=0x27 => Input::Pin(54 + (mux - 0x18)),
            0x1E => Input::Volts(VBG_VOLTS),
            0x1F => Input::Volts(0.0),
            _ => Input::Volts(0.0),
        },
    }
}

/// `ADC = Vin * 1024 / Vref`, truncated, clamped to 0..=1023. Never panics.
fn to_code(vin: f32, vref: f32) -> u16 {
    if vref.is_nan() || vref <= 0.0 {
        return 0;
    }
    let x = (vin / vref * 1024.0).floor();
    if x.is_nan() {
        0
    } else {
        x.clamp(0.0, 1023.0) as u16
    }
}

/// ADCL and ADCH bytes for a 10-bit result, honouring ADLAR.
fn data_bytes(raw: u16, adlar: bool) -> (u8, u8) {
    if adlar {
        let left = raw << 6;
        ((left & 0xFF) as u8, (left >> 8) as u8)
    } else {
        ((raw & 0xFF) as u8, ((raw >> 8) & 0x03) as u8)
    }
}

impl Peripheral for Adc {
    fn addresses(&self) -> &[RangeInclusive<u16>] {
        &self.addrs
    }

    fn read(&mut self, addr: u16, stored: u8, _ctx: &mut Ctx) -> u8 {
        let adlar = self.admux & ADLAR != 0;
        match addr {
            ADCL => {
                self.adcl_locked = true;
                data_bytes(self.data, adlar).0
            }
            ADCH => {
                let high = data_bytes(self.data, adlar).1;
                self.adcl_locked = false;
                if let Some(h) = self.hold.take() {
                    self.data = h;
                }
                high
            }
            ADCSRA => self.adcsra_value(),
            ADCSRB => self.adcsrb,
            ADMUX => self.admux,
            _ => stored,
        }
    }

    fn write(&mut self, addr: u16, value: u8, stored: u8, ctx: &mut Ctx) -> u8 {
        match addr {
            ADCSRA => {
                self.write_adcsra(value, ctx);
                self.adcsra_value()
            }
            ADCSRB => {
                self.adcsrb = value & self.adcsrb_mask();
                self.adcsrb
            }
            ADMUX => {
                self.admux = value & self.admux_mask();
                self.admux
            }
            // ADCL and ADCH are read-only.
            _ => stored,
        }
    }

    fn tick(&mut self, cycles: u32, ctx: &mut Ctx) {
        // Disabled and no pending enable: cycle() only zeroes the prescaler phase.
        if !self.enabled && self.adcsra & ADEN == 0 {
            self.phase = 0;
            return;
        }
        if self.is_idle() {
            // Only the prescaler phase moves; wrap it arithmetically (see `cycle`).
            let p = self.prescale();
            self.phase = (self.phase + cycles) % p;
            return;
        }
        for _ in 0..cycles {
            self.cycle(ctx);
        }
        self.apply_writes();
    }

    fn cycles_until_event(&self, _irq: &IrqController, _pins: &PinBus) -> u64 {
        // Disabled (tick only zeroes the phase) or enabled but idle (see `is_idle`).
        if (!self.enabled && self.adcsra & ADEN == 0) || self.is_idle() {
            u64::MAX
        } else {
            0
        }
    }

    fn on_irq_ack(&mut self, vector: u8, ctx: &mut Ctx) {
        if vector == self.vector() {
            self.adif = false;
            ctx.irq.clear(vector);
        }
    }

    fn reset(&mut self) {
        *self = Adc::new(self.variant, self.aref, self.avcc);
    }
}
