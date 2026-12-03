//! Linear voltage regulator (K3), LM7805 class: pins `in`, `gnd`, `out` (any order). Output is
//! `output_voltage_v` above `gnd` while the input is at least `dropout_v` higher; below that it follows
//! input - dropout (0 once the input is under the dropout). Output resistance `output_ohm`, constant
//! current limit `current_limit_a` (the output sags under a heavier load), it cannot sink current, and the
//! input draws output current + `quiescent_current_ma` (see `Element::Regulator`). Needs an input source:
//! a battery or the bench supply. No thermal shutdown or reverse protection. Output `out_volts`.
use crate::circuit::component::Component;
use crate::circuit::part::{self, Inputs, Outputs, PartModel, PartType};
use crate::circuit::solver::{Element, Solution, SolverOptions};
use serde::Deserialize;

pub static PART: PartType = PartType {
    type_name: "regulator",
    parse,
};

fn default_dropout() -> f64 {
    2.0
}
fn default_rout() -> f64 {
    0.1
}
fn default_limit() -> f64 {
    1.0
}
fn default_iq() -> f64 {
    5.0
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Params {
    output_voltage_v: f64,
    #[serde(default = "default_dropout")]
    dropout_v: f64,
    #[serde(default = "default_rout")]
    output_ohm: f64,
    #[serde(default = "default_limit")]
    current_limit_a: f64,
    #[serde(default = "default_iq")]
    quiescent_current_ma: f64,
}

struct Regulator {
    vin: usize,
    gnd: usize,
    out: usize,
    volts: f64,
    dropout: f64,
    rout: f64,
    ilimit: f64,
    iq: f64,
}

fn parse(t: &toml::Table, c: &Component) -> Result<Box<dyn PartModel>, String> {
    let p: Params = part::params(t)?;
    part::require_pin_count(c, "regulator", 3)?;
    if !(p.output_voltage_v.is_finite() && (1.0..=30.0).contains(&p.output_voltage_v)) {
        return Err("output_voltage_v must be within 1..=30".into());
    }
    if !(p.dropout_v.is_finite() && (0.0..=10.0).contains(&p.dropout_v)) {
        return Err("dropout_v must be within 0..=10".into());
    }
    part::positive("output_ohm", p.output_ohm, 100.0)?;
    part::positive("current_limit_a", p.current_limit_a, 100.0)?;
    if !(p.quiescent_current_ma.is_finite() && (0.0..=100.0).contains(&p.quiescent_current_ma)) {
        return Err("quiescent_current_ma must be within 0..=100".into());
    }
    Ok(Box::new(Regulator {
        vin: part::pin_index(c, "in")?,
        gnd: part::pin_index(c, "gnd")?,
        out: part::pin_index(c, "out")?,
        volts: p.output_voltage_v,
        dropout: p.dropout_v,
        rout: p.output_ohm,
        ilimit: p.current_limit_a,
        iq: p.quiescent_current_ma * 1e-3,
    }))
}

impl PartModel for Regulator {
    fn stamp(&self, nodes: &[usize], _: &Inputs, _: &SolverOptions, out: &mut Vec<Element>) {
        out.push(Element::Regulator {
            vin: nodes[self.vin],
            gnd: nodes[self.gnd],
            out: nodes[self.out],
            volts: self.volts,
            dropout: self.dropout,
            rout: self.rout,
            ilimit: self.ilimit,
            iq: self.iq,
        });
    }
    fn outputs(&self, _: f64, nodes: &[usize], sol: &Solution, out: &mut Outputs) {
        out.insert(
            "out_volts".into(),
            sol.voltages[nodes[self.out]] - sol.voltages[nodes[self.gnd]],
        );
    }
}
