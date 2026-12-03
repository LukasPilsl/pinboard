//! Bipolar transistor (K3): pins `emitter`, `base`, `collector` in any order (the TOML lists them in
//! datasheet package order, so 2N2222 / 2N3906 are E B C and BC547 is C B E). Piecewise-linear model, see
//! `Element::Bjt`: base-emitter knee `base_emitter_voltage_v` behind `base_resistance_ohm`, collector current
//! `beta` x base current while active, `saturation_voltage_v` behind `saturation_resistance_ohm` when
//! saturated, leakage only when cut off. `polarity` is "npn" or "pnp". Outputs `ic_ma` (collector current in
//! the device's own polarity, positive when conducting), `vbe` and `vce` (volts, device polarity, so a
//! conducting transistor reads about +0.65 / small positive for both kinds).
use crate::circuit::component::Component;
use crate::circuit::part::{self, Inputs, Outputs, PartModel, PartType};
use crate::circuit::solver::{Element, Solution, SolverOptions};
use serde::Deserialize;

pub static PART: PartType = PartType {
    type_name: "bjt",
    parse,
};

fn default_rb() -> f64 {
    5.0
}
fn default_rsat() -> f64 {
    1.0
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Params {
    polarity: String,
    base_emitter_voltage_v: f64,
    #[serde(default = "default_rb")]
    base_resistance_ohm: f64,
    beta: f64,
    saturation_voltage_v: f64,
    #[serde(default = "default_rsat")]
    saturation_resistance_ohm: f64,
}

struct Bjt {
    emitter: usize,
    base: usize,
    collector: usize,
    pnp: bool,
    vbe: f64,
    rb: f64,
    beta: f64,
    vce_sat: f64,
    rsat: f64,
}

fn parse(t: &toml::Table, c: &Component) -> Result<Box<dyn PartModel>, String> {
    let p: Params = part::params(t)?;
    part::require_pin_count(c, "bjt", 3)?;
    let pnp = match p.polarity.as_str() {
        "npn" => false,
        "pnp" => true,
        _ => return Err("polarity must be \"npn\" or \"pnp\"".into()),
    };
    if !(p.base_emitter_voltage_v.is_finite() && (0.3..=1.5).contains(&p.base_emitter_voltage_v)) {
        return Err("base_emitter_voltage_v must be within 0.3..=1.5".into());
    }
    if !(p.beta.is_finite() && (5.0..=2000.0).contains(&p.beta)) {
        return Err("beta must be within 5..=2000".into());
    }
    if !(p.saturation_voltage_v.is_finite() && (0.02..=1.0).contains(&p.saturation_voltage_v)) {
        return Err("saturation_voltage_v must be within 0.02..=1.0".into());
    }
    part::positive("base_resistance_ohm", p.base_resistance_ohm, 1e4)?;
    part::positive("saturation_resistance_ohm", p.saturation_resistance_ohm, 1e3)?;
    Ok(Box::new(Bjt {
        emitter: part::pin_index(c, "emitter")?,
        base: part::pin_index(c, "base")?,
        collector: part::pin_index(c, "collector")?,
        pnp,
        vbe: p.base_emitter_voltage_v,
        rb: p.base_resistance_ohm,
        beta: p.beta,
        vce_sat: p.saturation_voltage_v,
        rsat: p.saturation_resistance_ohm,
    }))
}

impl PartModel for Bjt {
    fn stamp(&self, nodes: &[usize], _: &Inputs, _: &SolverOptions, out: &mut Vec<Element>) {
        out.push(Element::Bjt {
            c: nodes[self.collector],
            b: nodes[self.base],
            e: nodes[self.emitter],
            pnp: self.pnp,
            vbe: self.vbe,
            rb: self.rb,
            beta: self.beta,
            vce_sat: self.vce_sat,
            rsat: self.rsat,
        });
    }
    fn outputs(&self, ma: f64, nodes: &[usize], sol: &Solution, out: &mut Outputs) {
        let sg = if self.pnp { -1.0 } else { 1.0 };
        let v = |i: usize| sol.voltages[nodes[i]];
        out.insert("ic_ma".into(), sg * ma);
        out.insert("vbe".into(), sg * (v(self.base) - v(self.emitter)));
        out.insert("vce".into(), sg * (v(self.collector) - v(self.emitter)));
    }
}
