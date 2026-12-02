//! NTC thermistor: two pins, beta equation `R = r25_ohm * exp(beta * (1/T - 1/298.15 K))`.
//! Input `temperature` is a slider 0..1 mapped linearly to -20..120 degC (default 25 degC).
use crate::circuit::component::Component;
use crate::circuit::part::{self, InputKind, InputSpec, Inputs, PartModel, PartType};
use crate::circuit::solver::{Element, SolverOptions};
use serde::Deserialize;

pub static PART: PartType = PartType {
    type_name: "ntc",
    parse,
};

pub const T_MIN_C: f64 = -20.0;
pub const T_MAX_C: f64 = 120.0;
const T0_K: f64 = 298.15;
const MIN_OHM: f64 = 1.0;
const MAX_OHM: f64 = 1e9;

fn default_r25() -> f64 {
    10e3
}
fn default_beta() -> f64 {
    3950.0
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Params {
    #[serde(default = "default_r25")]
    r25_ohm: f64,
    #[serde(default = "default_beta")]
    beta: f64,
}

struct Ntc {
    p: Params,
}

const INPUTS: &[InputSpec] = &[InputSpec {
    name: "temperature",
    kind: InputKind::Slider,
    default: (25.0 - T_MIN_C) / (T_MAX_C - T_MIN_C),
}];

/// Temperature in degC for a slider value 0..1 (non-finite counts as the default).
pub fn celsius(slider: f64) -> f64 {
    let s = if slider.is_finite() {
        slider.clamp(0.0, 1.0)
    } else {
        INPUTS[0].default
    };
    T_MIN_C + s * (T_MAX_C - T_MIN_C)
}

impl Ntc {
    fn ohm(&self, slider: f64) -> f64 {
        let t_k = celsius(slider) + 273.15;
        let r = self.p.r25_ohm * (self.p.beta * (1.0 / t_k - 1.0 / T0_K)).exp();
        let r = if r.is_finite() { r } else { MAX_OHM };
        r.clamp(MIN_OHM, MAX_OHM)
    }
}

fn parse(t: &toml::Table, c: &Component) -> Result<Box<dyn PartModel>, String> {
    let p: Params = part::params(t)?;
    part::require_pin_count(c, "ntc", 2)?;
    part::positive("r25_ohm", p.r25_ohm, MAX_OHM)?;
    part::positive("beta", p.beta, 10_000.0)?;
    Ok(Box::new(Ntc { p }))
}

impl PartModel for Ntc {
    fn inputs(&self) -> &'static [InputSpec] {
        INPUTS
    }
    fn stamp(&self, nodes: &[usize], inp: &Inputs, _: &SolverOptions, out: &mut Vec<Element>) {
        let s = inp.get("temperature").copied().unwrap_or(INPUTS[0].default);
        out.push(Element::Resistor {
            a: nodes[0],
            b: nodes[1],
            ohm: self.ohm(s),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ntc() -> Ntc {
        Ntc {
            p: Params {
                r25_ohm: default_r25(),
                beta: default_beta(),
            },
        }
    }
    fn slider(c: f64) -> f64 {
        (c - T_MIN_C) / (T_MAX_C - T_MIN_C)
    }

    #[test]
    fn beta_equation_known_answers() {
        let n = ntc();
        assert!((n.ohm(slider(25.0)) - 10_000.0).abs() < 1.0);
        assert!((n.ohm(slider(0.0)) - 33_620.0).abs() < 100.0); // catalog: 33.62k
        assert!((n.ohm(slider(50.0)) - 3_590.0).abs() < 20.0); // catalog: 3.59k
    }

    #[test]
    fn default_slider_is_25_celsius() {
        assert!((celsius(INPUTS[0].default) - 25.0).abs() < 1e-9);
    }

    #[test]
    fn extremes_are_finite_and_clamped() {
        let n = ntc();
        for s in [f64::NAN, f64::INFINITY, -9.0, 9.0, 0.0, 1.0] {
            let r = n.ohm(s);
            assert!(r.is_finite() && (1.0..=1e9).contains(&r), "{s}: {r}");
        }
        let hot = Ntc {
            p: Params {
                r25_ohm: 1e9,
                beta: 10_000.0,
            },
        };
        assert!(hot.ohm(0.0) <= 1e9);
        let cold = Ntc {
            p: Params {
                r25_ohm: 1e-3,
                beta: 10_000.0,
            },
        };
        assert!(cold.ohm(1.0) >= 1.0);
    }

    #[test]
    fn resistance_falls_as_temperature_rises() {
        let n = ntc();
        assert!(n.ohm(0.2) > n.ohm(0.4) && n.ohm(0.4) > n.ohm(0.9));
    }
}
