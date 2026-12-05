//! HC-SR04 ultrasonic distance sensor: pins `vcc`, `trig`, `echo`, `gnd`. K5 timed part.
//!
//! A TRIG pulse of at least 10 us (measured between the exact edge cycles) starts a measurement
//! when the sensor is idle: `burst_us` (about 300 us, the 40 kHz burst) after the trigger falls ECHO
//! goes high for `2 d / 343 m/s` (58.3 us per cm), then low again. Triggers while a measurement is
//! running, and pulses shorter than 10 us, are ignored. The distance comes from input
//! `distance_cm` (integer cm, 2 to 400, default 50) as it is when the trigger falls. ECHO is a
//! 25 ohm source (0 V idle, VCC high) present only while `vcc - gnd` is at least 4 V. Outputs
//! `echo` (0/1) and `distance_cm`.
use crate::circuit::component::Component;
use crate::circuit::part::{
    self, us_to_cycles, InputKind, InputSpec, Inputs, Outputs, PartModel, PartType,
};
use crate::circuit::solver::{Element, SolverOptions, Supply};
use serde::Deserialize;

pub static PART: PartType = PartType {
    type_name: "hc_sr04",
    parse,
};

pub const MIN_CM: f64 = 2.0;
pub const MAX_CM: f64 = 400.0;
const MIN_TRIG_US: f64 = 10.0;
const SPEED_OF_SOUND: f64 = 343.0;
const MIN_SUPPLY_V: f64 = 4.0;
const SUPPLY_LOAD_OHM: f64 = 330.0;
const TRIG_LOAD_OHM: f64 = 1e6;

const INPUTS: &[InputSpec] = &[InputSpec {
    name: "distance_cm",
    kind: InputKind::Choice(401),
    default: 50.0,
}];

fn d_burst() -> f64 {
    300.0
}
fn d_ohm() -> f64 {
    25.0
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Params {
    #[serde(default = "d_burst")]
    burst_us: f64,
    #[serde(default = "d_ohm")]
    output_ohm: f64,
}

struct Sr04 {
    vcc: usize,
    trig: usize,
    echo: usize,
    gnd: usize,
    burst: u64,
    ohm: f64,
    distance_cm: f64,
    // state
    trig_level: bool,
    trig_rise: Option<u64>,
    rise_at: Option<u64>,
    fall_at: Option<u64>,
    width: u64,
    echo_high: bool,
}

/// Echo width in microseconds for a distance (round trip at 343 m/s).
pub fn echo_us(cm: f64) -> f64 {
    2.0 * cm / 100.0 / SPEED_OF_SOUND * 1e6
}

fn parse(t: &toml::Table, c: &Component) -> Result<Box<dyn PartModel>, String> {
    let p: Params = part::params(t)?;
    part::require_pins(c, "hc_sr04", &["vcc", "trig", "echo", "gnd"])?;
    part::positive("burst_us", p.burst_us, 1e5)?;
    part::positive("output_ohm", p.output_ohm, 1e6)?;
    Ok(Box::new(Sr04 {
        vcc: part::pin_index(c, "vcc")?,
        trig: part::pin_index(c, "trig")?,
        echo: part::pin_index(c, "echo")?,
        gnd: part::pin_index(c, "gnd")?,
        burst: us_to_cycles(p.burst_us),
        ohm: p.output_ohm,
        distance_cm: INPUTS[0].default,
        trig_level: false,
        trig_rise: None,
        rise_at: None,
        fall_at: None,
        width: 0,
        echo_high: false,
    }))
}

impl PartModel for Sr04 {
    fn inputs(&self) -> &'static [InputSpec] {
        INPUTS
    }
    fn timed_capable(&self) -> bool {
        true
    }
    fn on_input(&mut self, name: &str, value: f64, _t: u64) {
        if name == "distance_cm" {
            self.distance_cm = value.clamp(MIN_CM, MAX_CM);
        }
    }
    fn stamp(&self, nodes: &[usize], _: &Inputs, _: &SolverOptions, out: &mut Vec<Element>) {
        out.push(Element::Resistor {
            a: nodes[self.vcc],
            b: nodes[self.gnd],
            ohm: SUPPLY_LOAD_OHM,
        });
        out.push(Element::Resistor {
            a: nodes[self.trig],
            b: nodes[self.gnd],
            ohm: TRIG_LOAD_OHM,
        });
        // High is the part's own VCC rail behind the output resistance, low is GND.
        out.push(Element::Source {
            node: nodes[self.echo],
            reference: if self.echo_high {
                nodes[self.vcc]
            } else {
                nodes[self.gnd]
            },
            volts: 0.0,
            ohm: self.ohm,
            supply: Some(Supply {
                pos: nodes[self.vcc],
                neg: nodes[self.gnd],
                min_v: MIN_SUPPLY_V,
            }),
        });
    }
    fn observe(&mut self, v: &[Option<f64>], board_vcc: f64, t: u64) -> bool {
        let vcc = part::supply_of(v, self.vcc, self.gnd, board_vcc);
        let g = v[self.gnd].unwrap_or(0.0);
        let powered = v[self.vcc].is_some_and(|x| x - g >= MIN_SUPPLY_V);
        let mut changed = false;
        if !powered {
            changed = self.echo_high;
            self.rise_at = None;
            self.fall_at = None;
            self.echo_high = false;
            self.trig_rise = None;
        }
        let now = part::schmitt(self.trig_level, v[self.trig].map(|x| x - g), vcc);
        if powered {
            if now && !self.trig_level {
                self.trig_rise = Some(t);
            } else if !now && self.trig_level {
                if let Some(r) = self.trig_rise.take() {
                    let busy = self.rise_at.is_some() || self.fall_at.is_some();
                    if !busy && (t - r) >= us_to_cycles(MIN_TRIG_US) {
                        self.width = us_to_cycles(echo_us(self.distance_cm));
                        self.rise_at = Some(t + self.burst);
                    }
                }
            }
        }
        self.trig_level = now;
        changed
    }
    fn min_event_latency(&self) -> Option<u64> {
        Some(self.burst)
    }
    fn next_event(&self) -> Option<u64> {
        self.rise_at.or(self.fall_at)
    }
    fn fire(&mut self, t: u64) -> bool {
        let before = self.echo_high;
        if let Some(r) = self.rise_at.filter(|&r| r <= t) {
            self.rise_at = None;
            self.echo_high = true;
            self.fall_at = Some(r + self.width);
        }
        if self.fall_at.is_some_and(|f| f <= t) {
            self.fall_at = None;
            self.echo_high = false;
        }
        before != self.echo_high
    }
    fn timed_outputs(&self, out: &mut Outputs) {
        out.insert("echo".into(), f64::from(u8::from(self.echo_high)));
        out.insert("distance_cm".into(), self.distance_cm);
    }
}
