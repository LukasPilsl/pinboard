//! Diode family on one model: `anode`, `cathode`. Piecewise-linear forward knee (`vf`, `rs`),
//! optional reverse breakdown (`breakdown_voltage_v`, `breakdown_resistance_ohm`) for zeners.
//! Silicon, Schottky and zener parts differ only in their TOML numbers.
use crate::circuit::component::Component;
use crate::circuit::part::{self, Inputs, PartModel, PartType};
use crate::circuit::solver::{Element, SolverOptions};
use serde::Deserialize;

pub static PART: PartType = PartType {
    type_name: "diode",
    parse,
};

fn default_rs() -> f64 {
    1.0
}
fn default_rz() -> f64 {
    1.0
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Params {
    forward_voltage_v: f64,
    #[serde(default = "default_rs")]
    series_resistance_ohm: f64,
    breakdown_voltage_v: Option<f64>,
    #[serde(default = "default_rz")]
    breakdown_resistance_ohm: f64,
}

struct Diode {
    anode: usize,
    cathode: usize,
    vf: f64,
    rs: f64,
    vz: Option<f64>,
    rz: f64,
}

fn parse(t: &toml::Table, c: &Component) -> Result<Box<dyn PartModel>, String> {
    let p: Params = part::params(t)?;
    part::require_pins(c, "diode", &["anode", "cathode"])?;
    if !(p.forward_voltage_v.is_finite() && (0.05..=5.0).contains(&p.forward_voltage_v)) {
        return Err("forward_voltage_v must be within 0.05..=5.0".into());
    }
    part::positive("series_resistance_ohm", p.series_resistance_ohm, 1e6)?;
    part::positive("breakdown_resistance_ohm", p.breakdown_resistance_ohm, 1e6)?;
    if let Some(z) = p.breakdown_voltage_v {
        if !(z.is_finite() && (1.0..=200.0).contains(&z)) {
            return Err("breakdown_voltage_v must be within 1.0..=200.0".into());
        }
    }
    Ok(Box::new(Diode {
        anode: part::pin_index(c, "anode")?,
        cathode: part::pin_index(c, "cathode")?,
        vf: p.forward_voltage_v,
        rs: p.series_resistance_ohm,
        vz: p.breakdown_voltage_v,
        rz: p.breakdown_resistance_ohm,
    }))
}

impl PartModel for Diode {
    fn stamp(&self, nodes: &[usize], _: &Inputs, _: &SolverOptions, out: &mut Vec<Element>) {
        out.push(Element::Diode {
            anode: nodes[self.anode],
            cathode: nodes[self.cathode],
            vf: self.vf,
            rs: self.rs,
            vz: self.vz,
            rz: self.rz,
        });
    }
}
