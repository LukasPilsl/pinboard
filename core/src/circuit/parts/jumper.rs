//! Zero-ohm connection between its two pins (merged before solving).
use crate::circuit::component::Component;
use crate::circuit::part::{self, Inputs, PartModel, PartType};
use crate::circuit::solver::{Element, SolverOptions};
use serde::Deserialize;

pub static PART: PartType = PartType {
    type_name: "jumper",
    parse,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Params {}

struct Jumper;

fn parse(t: &toml::Table, c: &Component) -> Result<Box<dyn PartModel>, String> {
    let _: Params = part::params(t)?;
    part::require_pin_count(c, "jumper", 2)?;
    Ok(Box::new(Jumper))
}

impl PartModel for Jumper {
    fn merged_pins(&self) -> Vec<(usize, usize)> {
        vec![(0, 1)]
    }
    fn spans_breadboards(&self) -> bool {
        true
    }
    fn stamp(&self, _: &[usize], _: &Inputs, _: &SolverOptions, _: &mut Vec<Element>) {}
}
