//! Fixed resistor between pins 0 and 1.
use crate::circuit::component::Component;
use crate::circuit::part::{self, Inputs, PartModel, PartType};
use crate::circuit::solver::{Element, SolverOptions};
use serde::Deserialize;

pub static PART: PartType = PartType {
    type_name: "resistor",
    parse,
};

const MAX_OHM: f64 = 1e12;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Params {
    resistance_ohm: f64,
}

struct Resistor {
    ohm: f64,
}

fn parse(t: &toml::Table, c: &Component) -> Result<Box<dyn PartModel>, String> {
    let p: Params = part::params(t)?;
    part::require_pin_count(c, "resistor", 2)?;
    part::positive("resistance_ohm", p.resistance_ohm, MAX_OHM)?;
    Ok(Box::new(Resistor {
        ohm: p.resistance_ohm,
    }))
}

impl PartModel for Resistor {
    fn stamp(&self, nodes: &[usize], _: &Inputs, _: &SolverOptions, out: &mut Vec<Element>) {
        out.push(Element::Resistor {
            a: nodes[0],
            b: nodes[1],
            ohm: self.ohm,
        });
    }
}
