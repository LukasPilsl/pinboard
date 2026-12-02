//! Potentiometer: pins `a`, `wiper`, `b`; track `resistance_ohm` end to end.
//! Input `position`: 0 = wiper at a, 1 = at b.
use crate::circuit::component::Component;
use crate::circuit::part::{self, InputKind, InputSpec, Inputs, PartModel, PartType};
use crate::circuit::solver::{Element, SolverOptions};
use serde::Deserialize;

pub static PART: PartType = PartType {
    type_name: "potentiometer",
    parse,
};

const MAX_OHM: f64 = 1e12;
/// Smallest track segment (wiper contact resistance).
const MIN_OHM: f64 = 0.01;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Params {
    resistance_ohm: f64,
}

struct Pot {
    a: usize,
    w: usize,
    b: usize,
    ohm: f64,
}

const INPUTS: &[InputSpec] = &[InputSpec {
    name: "position",
    kind: InputKind::Slider,
    default: 0.5,
}];

fn parse(t: &toml::Table, c: &Component) -> Result<Box<dyn PartModel>, String> {
    let p: Params = part::params(t)?;
    part::require_pins(c, "potentiometer", &["a", "wiper", "b"])?;
    part::positive("resistance_ohm", p.resistance_ohm, MAX_OHM)?;
    Ok(Box::new(Pot {
        a: part::pin_index(c, "a")?,
        w: part::pin_index(c, "wiper")?,
        b: part::pin_index(c, "b")?,
        ohm: p.resistance_ohm,
    }))
}

impl PartModel for Pot {
    fn inputs(&self) -> &'static [InputSpec] {
        INPUTS
    }
    fn stamp(&self, nodes: &[usize], inp: &Inputs, _: &SolverOptions, out: &mut Vec<Element>) {
        let p = inp
            .get("position")
            .copied()
            .filter(|v| v.is_finite())
            .map_or(0.5, |v| v.clamp(0.0, 1.0));
        out.push(Element::Resistor {
            a: nodes[self.a],
            b: nodes[self.w],
            ohm: (p * self.ohm).max(MIN_OHM),
        });
        out.push(Element::Resistor {
            a: nodes[self.w],
            b: nodes[self.b],
            ohm: ((1.0 - p) * self.ohm).max(MIN_OHM),
        });
    }
}
