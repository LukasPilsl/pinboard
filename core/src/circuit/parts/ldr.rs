//! Photoresistor (LDR, e.g. GL5528): two pins, resistance falls with light.
//! Input `light` is a slider 0..1 mapped on a log axis to 0.01..10000 lux (default 0.5 = 10 lux).
//! `R = r10_ohm * (10 / lux)^gamma`, held between `bright_ohm` and `dark_ohm`.
use crate::circuit::component::Component;
use crate::circuit::part::{self, InputKind, InputSpec, Inputs, PartModel, PartType};
use crate::circuit::solver::{Element, SolverOptions};
use serde::Deserialize;

pub static PART: PartType = PartType {
    type_name: "ldr",
    parse,
};

/// log10(lux) at slider 0 and the number of decades the slider spans (0.01 .. 10000 lux).
const LOG_LUX_MIN: f64 = -2.0;
const LOG_LUX_SPAN: f64 = 6.0;
const MIN_OHM: f64 = 1.0;
const MAX_OHM: f64 = 1e9;

/// Illuminance in lux for a slider value 0..1 (non-finite counts as the default).
pub fn lux(slider: f64) -> f64 {
    let s = if slider.is_finite() {
        slider.clamp(0.0, 1.0)
    } else {
        INPUTS[0].default
    };
    10f64.powf(LOG_LUX_MIN + LOG_LUX_SPAN * s)
}

fn default_r10() -> f64 {
    10e3
}
fn default_gamma() -> f64 {
    0.7
}
fn default_dark() -> f64 {
    1e6
}
fn default_bright() -> f64 {
    100.0
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Params {
    #[serde(default = "default_r10")]
    r10_ohm: f64,
    #[serde(default = "default_gamma")]
    gamma: f64,
    #[serde(default = "default_dark")]
    dark_ohm: f64,
    #[serde(default = "default_bright")]
    bright_ohm: f64,
}

struct Ldr {
    p: Params,
}

const INPUTS: &[InputSpec] = &[InputSpec {
    name: "light",
    kind: InputKind::Slider,
    default: 0.5,
}];

impl Ldr {
    /// Resistance at a slider value, always finite and inside [bright_ohm, dark_ohm].
    fn ohm(&self, slider: f64) -> f64 {
        let r = self.p.r10_ohm * (10.0 / lux(slider)).powf(self.p.gamma);
        let r = if r.is_finite() { r } else { self.p.dark_ohm };
        r.clamp(self.p.bright_ohm, self.p.dark_ohm)
            .clamp(MIN_OHM, MAX_OHM)
    }
}

fn parse(t: &toml::Table, c: &Component) -> Result<Box<dyn PartModel>, String> {
    let p: Params = part::params(t)?;
    part::require_pin_count(c, "ldr", 2)?;
    part::positive("r10_ohm", p.r10_ohm, MAX_OHM)?;
    part::positive("gamma", p.gamma, 3.0)?;
    part::positive("dark_ohm", p.dark_ohm, MAX_OHM)?;
    part::positive("bright_ohm", p.bright_ohm, MAX_OHM)?;
    if p.bright_ohm > p.dark_ohm {
        return Err("bright_ohm must not exceed dark_ohm".into());
    }
    Ok(Box::new(Ldr { p }))
}

impl PartModel for Ldr {
    fn inputs(&self) -> &'static [InputSpec] {
        INPUTS
    }
    fn stamp(&self, nodes: &[usize], inp: &Inputs, _: &SolverOptions, out: &mut Vec<Element>) {
        let s = inp.get("light").copied().unwrap_or(INPUTS[0].default);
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

    fn ldr() -> Ldr {
        Ldr {
            p: Params {
                r10_ohm: default_r10(),
                gamma: default_gamma(),
                dark_ohm: default_dark(),
                bright_ohm: default_bright(),
            },
        }
    }

    #[test]
    fn lux_axis_is_logarithmic() {
        assert!((lux(0.0) - 0.01).abs() < 1e-12);
        assert!((lux(0.5) - 10.0).abs() < 1e-9);
        assert!((lux(1.0) - 1e4).abs() < 1e-6);
        assert!((lux(2.0 / 3.0) - 100.0).abs() < 1e-6);
    }

    #[test]
    fn known_resistances() {
        let l = ldr();
        assert!((l.ohm(0.5) - 10_000.0).abs() < 1e-6); // 10 lux
        let r100 = 10_000.0 * 0.1f64.powf(0.7); // 1995.26 ohm at 100 lux
        assert!((l.ohm(2.0 / 3.0) - r100).abs() < 1e-3);
        assert!((r100 - 1995.26).abs() < 0.01);
        assert_eq!(l.ohm(0.0), 1e6); // dark: clamped to dark_ohm
        assert_eq!(l.ohm(1.0), 100.0); // very bright: clamped to bright_ohm
    }

    #[test]
    fn extreme_inputs_stay_finite_and_in_range() {
        let l = ldr();
        for s in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -5.0, 5.0] {
            let r = l.ohm(s);
            assert!(r.is_finite() && (100.0..=1e6).contains(&r), "{s}: {r}");
        }
    }

    #[test]
    fn resistance_falls_monotonically_with_light() {
        let l = ldr();
        let mut prev = f64::INFINITY;
        for i in 0..=100 {
            let r = l.ohm(f64::from(i) / 100.0);
            assert!(r <= prev);
            prev = r;
        }
    }
}
