//! LED: piecewise-linear diode, `anode` then `cathode`. Output `brightness` = clamp(I / max).
use crate::circuit::component::{Component, LedColor};
use crate::circuit::part::{self, Inputs, Outputs, PartModel, PartType};
use crate::circuit::solver::{Element, Solution, SolverOptions};
use serde::Deserialize;

pub static PART: PartType = PartType {
    type_name: "led",
    parse,
};

const MAX_CURRENT_MA: f64 = 10_000.0;
const MAX_SERIES_OHM: f64 = 1e6;

fn default_max_current_ma() -> f64 {
    20.0
}
fn default_series_ohm() -> f64 {
    1.0
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Params {
    color: LedColor,
    forward_voltage_v: Option<f64>,
    #[serde(default = "default_max_current_ma")]
    max_current_ma: f64,
    #[serde(default = "default_series_ohm")]
    series_resistance_ohm: f64,
}

/// Effective forward voltage of an LED `[behavior]` table (explicit value or color default).
pub fn forward_voltage_v(t: &toml::Table) -> Option<f64> {
    let p: Params = part::params(t).ok()?;
    Some(
        p.forward_voltage_v
            .unwrap_or(p.color.default_forward_voltage_v()),
    )
}

struct Led {
    anode: usize,
    cathode: usize,
    vf: f64,
    rs: f64,
    max_ma: f64,
}

fn parse(t: &toml::Table, c: &Component) -> Result<Box<dyn PartModel>, String> {
    let p: Params = part::params(t)?;
    part::require_pins(c, "led", &["anode", "cathode"])?;
    let vf = p
        .forward_voltage_v
        .unwrap_or(p.color.default_forward_voltage_v());
    if !(0.5..=5.0).contains(&vf) {
        return Err("forward_voltage_v must be within 0.5..=5.0".into());
    }
    if !(p.max_current_ma.is_finite() && p.max_current_ma > 0.0) {
        return Err("max_current_ma must be positive".into());
    }
    if p.max_current_ma > MAX_CURRENT_MA {
        return Err(format!("max_current_ma must be at most {MAX_CURRENT_MA}"));
    }
    part::positive(
        "series_resistance_ohm",
        p.series_resistance_ohm,
        MAX_SERIES_OHM,
    )?;
    Ok(Box::new(Led {
        anode: part::pin_index(c, "anode")?,
        cathode: part::pin_index(c, "cathode")?,
        vf,
        rs: p.series_resistance_ohm,
        max_ma: p.max_current_ma,
    }))
}

impl PartModel for Led {
    fn stamp(&self, nodes: &[usize], _: &Inputs, _: &SolverOptions, out: &mut Vec<Element>) {
        out.push(Element::Led {
            anode: nodes[self.anode],
            cathode: nodes[self.cathode],
            vf: self.vf,
            rs: self.rs,
        });
    }
    fn outputs(&self, ma: f64, _: &[usize], _: &Solution, out: &mut Outputs) {
        let b = if self.max_ma > 0.0 {
            ma / self.max_ma
        } else {
            0.0
        };
        out.insert("brightness".into(), b.clamp(0.0, 1.0));
    }
}
