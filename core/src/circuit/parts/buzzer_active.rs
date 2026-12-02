//! Active piezo buzzer (internal oscillator): `plus`, `minus`. Modelled as a resistive load;
//! output `sounding` is 1 while the supply across it (plus minus minus) reaches `min_voltage_v`,
//! else 0. Polarity matters: reversed it draws current but stays silent. No audio here (K8).
use crate::circuit::component::Component;
use crate::circuit::part::{self, Inputs, Outputs, PartModel, PartType};
use crate::circuit::solver::{Element, Solution, SolverOptions};
use serde::Deserialize;

pub static PART: PartType = PartType {
    type_name: "buzzer_active",
    parse,
};

const MAX_OHM: f64 = 1e6;

fn default_resistance_ohm() -> f64 {
    150.0
}
fn default_min_voltage_v() -> f64 {
    2.0
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Params {
    #[serde(default = "default_resistance_ohm")]
    resistance_ohm: f64,
    #[serde(default = "default_min_voltage_v")]
    min_voltage_v: f64,
}

struct Buzzer {
    plus: usize,
    minus: usize,
    ohm: f64,
    min_v: f64,
}

fn parse(t: &toml::Table, c: &Component) -> Result<Box<dyn PartModel>, String> {
    let p: Params = part::params(t)?;
    part::require_pins(c, "buzzer_active", &["plus", "minus"])?;
    part::positive("resistance_ohm", p.resistance_ohm, MAX_OHM)?;
    part::positive("min_voltage_v", p.min_voltage_v, 24.0)?;
    Ok(Box::new(Buzzer {
        plus: part::pin_index(c, "plus")?,
        minus: part::pin_index(c, "minus")?,
        ohm: p.resistance_ohm,
        min_v: p.min_voltage_v,
    }))
}

impl PartModel for Buzzer {
    fn stamp(&self, nodes: &[usize], _: &Inputs, _: &SolverOptions, out: &mut Vec<Element>) {
        out.push(Element::Resistor {
            a: nodes[self.plus],
            b: nodes[self.minus],
            ohm: self.ohm,
        });
    }
    fn outputs(&self, _: f64, nodes: &[usize], sol: &Solution, out: &mut Outputs) {
        let v = sol.voltages[nodes[self.plus]] - sol.voltages[nodes[self.minus]];
        out.insert("sounding".into(), if v >= self.min_v { 1.0 } else { 0.0 });
    }
}
