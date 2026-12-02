//! Ball tilt switch: pins `a`, `b`, closed while input `tilt` = 1 (tipped so the ball bridges the
//! contacts). Optional `closed_ohm` / `open_ohm` override the solver's button resistances.
use crate::circuit::component::Component;
use crate::circuit::part::{self, InputKind, InputSpec, Inputs, PartModel, PartType};
use crate::circuit::solver::{Element, SolverOptions, SwitchControl};
use serde::Deserialize;

pub static PART: PartType = PartType {
    type_name: "tilt_switch",
    parse,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Params {
    closed_ohm: Option<f64>,
    open_ohm: Option<f64>,
}

struct Tilt {
    a: usize,
    b: usize,
    closed_ohm: Option<f64>,
    open_ohm: Option<f64>,
}

const INPUTS: &[InputSpec] = &[InputSpec {
    name: "tilt",
    kind: InputKind::Toggle,
    default: 0.0,
}];

fn parse(t: &toml::Table, c: &Component) -> Result<Box<dyn PartModel>, String> {
    let p: Params = part::params(t)?;
    if let Some(v) = p.closed_ohm {
        part::positive("closed_ohm", v, 1e6)?;
    }
    if let Some(v) = p.open_ohm {
        part::positive("open_ohm", v, 1e15)?;
    }
    part::require_pins(c, "tilt_switch", &["a", "b"])?;
    Ok(Box::new(Tilt {
        a: part::pin_index(c, "a")?,
        b: part::pin_index(c, "b")?,
        closed_ohm: p.closed_ohm,
        open_ohm: p.open_ohm,
    }))
}

impl PartModel for Tilt {
    fn inputs(&self) -> &'static [InputSpec] {
        INPUTS
    }
    fn stamp(&self, nodes: &[usize], inp: &Inputs, o: &SolverOptions, out: &mut Vec<Element>) {
        out.push(Element::Switch {
            a: nodes[self.a],
            b: nodes[self.b],
            on_ohm: self.closed_ohm.unwrap_or(o.button_closed_ohm),
            off_ohm: self.open_ohm.unwrap_or(o.button_open_ohm),
            control: SwitchControl::Closed(inp.get("tilt").is_some_and(|v| *v >= 0.5)),
        });
    }
}
