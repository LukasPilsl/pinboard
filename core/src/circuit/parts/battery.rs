//! Battery: pins `plus`, `minus`. A floating voltage source (`Element::Battery`) of `voltage_v`
//! behind `internal_resistance_ohm`; it needs no shared ground with the board. Output `volts` is
//! the terminal voltage V(plus) - V(minus) under load. Cell models are TOML-only: 9 V, 2xAA, 4xAA
//! and CR2032 differ in their numbers.
use crate::circuit::component::Component;
use crate::circuit::part::{self, Inputs, Outputs, PartModel, PartType};
use crate::circuit::solver::{Element, Solution, SolverOptions};
use serde::Deserialize;

pub static PART: PartType = PartType {
    type_name: "battery",
    parse,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Params {
    voltage_v: f64,
    internal_resistance_ohm: f64,
}

struct Battery {
    plus: usize,
    minus: usize,
    volts: f64,
    ohm: f64,
}

fn parse(t: &toml::Table, c: &Component) -> Result<Box<dyn PartModel>, String> {
    let p: Params = part::params(t)?;
    part::require_pins(c, "battery", &["plus", "minus"])?;
    if !(p.voltage_v.is_finite() && (0.1..=60.0).contains(&p.voltage_v)) {
        return Err("voltage_v must be within 0.1..=60.0".into());
    }
    if !(p.internal_resistance_ohm.is_finite() && (1e-3..=1e4).contains(&p.internal_resistance_ohm))
    {
        return Err("internal_resistance_ohm must be within 0.001..=10000".into());
    }
    Ok(Box::new(Battery {
        plus: part::pin_index(c, "plus")?,
        minus: part::pin_index(c, "minus")?,
        volts: p.voltage_v,
        ohm: p.internal_resistance_ohm,
    }))
}

impl PartModel for Battery {
    fn stamp(&self, nodes: &[usize], _: &Inputs, _: &SolverOptions, out: &mut Vec<Element>) {
        out.push(Element::Battery {
            pos: nodes[self.plus],
            neg: nodes[self.minus],
            volts: self.volts,
            ohm: self.ohm,
        });
    }
    fn outputs(&self, _: f64, nodes: &[usize], sol: &Solution, out: &mut Outputs) {
        out.insert(
            "volts".into(),
            sol.voltages[nodes[self.plus]] - sol.voltages[nodes[self.minus]],
        );
    }
}
