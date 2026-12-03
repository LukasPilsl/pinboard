//! Enhancement MOSFET (K3): pins `gate`, `drain`, `source` in any order (TOML lists datasheet package
//! order). Shichman-Hodges level 1 with channel-length modulation 0.01 /V, see `Element::Mosfet`. The
//! datasheet numbers are `threshold_voltage_v` (magnitude, for both polarities), `rds_on_ohm` measured at
//! `rds_on_vgs_v` (magnitude); the model derives kp = 1 / (rds_on x (vgs - vth)). `polarity` is "n" or "p".
//! No gate current, no body diode, no capacitance. Outputs `id_ma` (channel current in the device's own
//! polarity, positive when conducting), `vgs` (device polarity, positive when on) and `vds`.
use crate::circuit::component::Component;
use crate::circuit::part::{self, Inputs, Outputs, PartModel, PartType};
use crate::circuit::solver::{Element, Solution, SolverOptions};
use serde::Deserialize;

pub static PART: PartType = PartType {
    type_name: "mosfet",
    parse,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Params {
    polarity: String,
    threshold_voltage_v: f64,
    rds_on_ohm: f64,
    rds_on_vgs_v: f64,
}

struct Mosfet {
    gate: usize,
    drain: usize,
    source: usize,
    pmos: bool,
    vth: f64,
    kp: f64,
}

fn parse(t: &toml::Table, c: &Component) -> Result<Box<dyn PartModel>, String> {
    let p: Params = part::params(t)?;
    part::require_pin_count(c, "mosfet", 3)?;
    let pmos = match p.polarity.as_str() {
        "n" => false,
        "p" => true,
        _ => return Err("polarity must be \"n\" or \"p\"".into()),
    };
    if !(p.threshold_voltage_v.is_finite() && (0.2..=6.0).contains(&p.threshold_voltage_v)) {
        return Err("threshold_voltage_v must be within 0.2..=6.0".into());
    }
    part::positive("rds_on_ohm", p.rds_on_ohm, 1e3)?;
    if !(p.rds_on_vgs_v.is_finite() && p.rds_on_vgs_v > p.threshold_voltage_v + 0.5) {
        return Err("rds_on_vgs_v must exceed threshold_voltage_v by at least 0.5".into());
    }
    if p.rds_on_vgs_v > 40.0 {
        return Err("rds_on_vgs_v must be at most 40".into());
    }
    let kp = 1.0 / (p.rds_on_ohm * (p.rds_on_vgs_v - p.threshold_voltage_v));
    if !(kp.is_finite() && (1e-6..=1e5).contains(&kp)) {
        return Err("rds_on_ohm gives a transconductance outside 1e-6..=1e5 A/V^2".into());
    }
    Ok(Box::new(Mosfet {
        gate: part::pin_index(c, "gate")?,
        drain: part::pin_index(c, "drain")?,
        source: part::pin_index(c, "source")?,
        pmos,
        vth: p.threshold_voltage_v,
        kp,
    }))
}

impl PartModel for Mosfet {
    fn stamp(&self, nodes: &[usize], _: &Inputs, _: &SolverOptions, out: &mut Vec<Element>) {
        out.push(Element::Mosfet {
            d: nodes[self.drain],
            g: nodes[self.gate],
            s: nodes[self.source],
            pmos: self.pmos,
            vth: self.vth,
            kp: self.kp,
        });
    }
    fn outputs(&self, ma: f64, nodes: &[usize], sol: &Solution, out: &mut Outputs) {
        let sg = if self.pmos { -1.0 } else { 1.0 };
        let v = |i: usize| sol.voltages[nodes[i]];
        out.insert("id_ma".into(), sg * ma);
        out.insert("vgs".into(), sg * (v(self.gate) - v(self.source)));
        out.insert("vds".into(), sg * (v(self.drain) - v(self.source)));
    }
}
