//! Hobby servo (SG90 class): pins `gnd`, `vcc`, `signal` (lead order brown, red, orange). K5 timed part.
//!
//! The model measures the high pulse width on `signal` from the exact edge cycles (a 16 MHz
//! cycle is 62.5 ns). A valid pulse (400 to 2600 us) sets the target angle, mapped linearly from
//! `min_pulse_us` (0 deg) to `max_pulse_us` (180 deg) and clamped. The Arduino `Servo` library
//! writes 544 us for `write(0)` and 2400 us for `write(180)`, so those are the defaults and
//! `write(a)` lands on `a` degrees (1.0 ms is 44 deg, 1.5 ms 91 deg, 2.0 ms 135 deg).
//! Outputs: `angle` (deg), `target` (deg, -1 before the first pulse), `pulse_us` (last valid
//! width), `active` (1 while valid pulses arrive less than `hold_ms` apart; with no pulses the
//! horn holds its last position). The horn moves toward the target at `speed_dps` (SG90: 60 deg
//! in 0.1 s = 600 deg/s) and starts at 90 deg. It needs `vcc - gnd` of at least 3.5 V to move
//! or measure.
use crate::circuit::component::Component;
use crate::circuit::part::{self, us_to_cycles, Inputs, Outputs, PartModel, PartType, CLOCK_HZ};
use crate::circuit::solver::{Element, SolverOptions};
use serde::Deserialize;

pub static PART: PartType = PartType {
    type_name: "servo",
    parse,
};

const MIN_SUPPLY_V: f64 = 3.5;
/// Idle supply current stand-in (about 10 mA at 5 V).
const SUPPLY_LOAD_OHM: f64 = 500.0;
const SIGNAL_LOAD_OHM: f64 = 100e3;
const MIN_VALID_US: f64 = 400.0;
const MAX_VALID_US: f64 = 2600.0;

fn d_min() -> f64 {
    544.0
}
fn d_max() -> f64 {
    2400.0
}
fn d_speed() -> f64 {
    600.0
}
fn d_hold() -> f64 {
    100.0
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Params {
    #[serde(default = "d_min")]
    min_pulse_us: f64,
    #[serde(default = "d_max")]
    max_pulse_us: f64,
    #[serde(default = "d_speed")]
    speed_dps: f64,
    #[serde(default = "d_hold")]
    hold_ms: f64,
}

struct Servo {
    sig: usize,
    vcc: usize,
    gnd: usize,
    min_us: f64,
    max_us: f64,
    speed: f64,
    hold_cycles: u64,
    // state
    level: bool,
    rise: Option<u64>,
    powered: bool,
    target: Option<f64>,
    angle: f64,
    t: u64,
    last_pulse: Option<u64>,
    pulse_us: f64,
}

fn parse(t: &toml::Table, c: &Component) -> Result<Box<dyn PartModel>, String> {
    let p: Params = part::params(t)?;
    part::require_pins(c, "servo", &["gnd", "vcc", "signal"])?;
    part::positive("min_pulse_us", p.min_pulse_us, 1e4)?;
    part::positive("max_pulse_us", p.max_pulse_us, 1e4)?;
    if p.max_pulse_us <= p.min_pulse_us {
        return Err("max_pulse_us must exceed min_pulse_us".into());
    }
    part::positive("speed_dps", p.speed_dps, 1e5)?;
    part::positive("hold_ms", p.hold_ms, 1e5)?;
    Ok(Box::new(Servo {
        sig: part::pin_index(c, "signal")?,
        vcc: part::pin_index(c, "vcc")?,
        gnd: part::pin_index(c, "gnd")?,
        min_us: p.min_pulse_us,
        max_us: p.max_pulse_us,
        speed: p.speed_dps,
        hold_cycles: us_to_cycles(p.hold_ms * 1000.0),
        level: false,
        rise: None,
        powered: false,
        target: None,
        angle: 90.0,
        t: 0,
        last_pulse: None,
        pulse_us: 0.0,
    }))
}

impl Servo {
    fn angle_for(&self, us: f64) -> f64 {
        ((us - self.min_us) / (self.max_us - self.min_us) * 180.0).clamp(0.0, 180.0)
    }
}

impl PartModel for Servo {
    fn stamp(&self, nodes: &[usize], _: &Inputs, _: &SolverOptions, out: &mut Vec<Element>) {
        out.push(Element::Resistor {
            a: nodes[self.vcc],
            b: nodes[self.gnd],
            ohm: SUPPLY_LOAD_OHM,
        });
        out.push(Element::Resistor {
            a: nodes[self.sig],
            b: nodes[self.gnd],
            ohm: SIGNAL_LOAD_OHM,
        });
    }
    fn timed_capable(&self) -> bool {
        true
    }
    fn advance(&mut self, t: u64) {
        if t <= self.t {
            return;
        }
        if self.powered {
            if let Some(target) = self.target {
                let max = self.speed * (t - self.t) as f64 / CLOCK_HZ;
                let d = target - self.angle;
                self.angle += d.clamp(-max, max);
            }
        }
        self.t = t;
    }
    fn observe(&mut self, v: &[Option<f64>], board_vcc: f64, t: u64) -> bool {
        let vcc = part::supply_of(v, self.vcc, self.gnd, board_vcc);
        let g = v[self.gnd].unwrap_or(0.0);
        self.powered = v[self.vcc].is_some_and(|x| x - g >= MIN_SUPPLY_V);
        let now = part::schmitt(self.level, v[self.sig].map(|x| x - g), vcc);
        if self.powered {
            if now && !self.level {
                self.rise = Some(t);
            } else if !now && self.level {
                if let Some(r) = self.rise.take() {
                    let us = (t - r) as f64 * 1e6 / CLOCK_HZ;
                    if (MIN_VALID_US..=MAX_VALID_US).contains(&us) {
                        self.target = Some(self.angle_for(us));
                        self.pulse_us = us;
                        self.last_pulse = Some(t);
                    }
                }
            }
        } else {
            self.rise = None;
        }
        self.level = now;
        false
    }
    fn timed_outputs(&self, out: &mut Outputs) {
        out.insert("angle".into(), self.angle);
        out.insert("target".into(), self.target.unwrap_or(-1.0));
        out.insert("pulse_us".into(), self.pulse_us);
        let active = self
            .last_pulse
            .is_some_and(|p| self.t.saturating_sub(p) <= self.hold_cycles);
        out.insert("active".into(), f64::from(u8::from(active)));
    }
}
