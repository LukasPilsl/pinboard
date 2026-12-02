//! 8-position DIP switch: eight independent SPST switches. Pins `a1`..`a8`, `b1`..`b8`; position
//! `n` joins `an` and `bn` when input `swn` = 1. Optional `closed_ohm` / `open_ohm` override the
//! solver's button resistances.
use crate::circuit::component::Component;
use crate::circuit::part::{self, InputKind, InputSpec, Inputs, PartModel, PartType};
use crate::circuit::solver::{Element, SolverOptions, SwitchControl};
use serde::Deserialize;

pub static PART: PartType = PartType {
    type_name: "dip_switch_8",
    parse,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Params {
    closed_ohm: Option<f64>,
    open_ohm: Option<f64>,
}

struct Dip {
    /// Pin index pairs (a, b) of positions 1..=8.
    pairs: [(usize, usize); 8],
    closed_ohm: Option<f64>,
    open_ohm: Option<f64>,
}

const fn toggle(name: &'static str) -> InputSpec {
    InputSpec {
        name,
        kind: InputKind::Toggle,
        default: 0.0,
    }
}

const INPUTS: &[InputSpec] = &[
    toggle("sw1"),
    toggle("sw2"),
    toggle("sw3"),
    toggle("sw4"),
    toggle("sw5"),
    toggle("sw6"),
    toggle("sw7"),
    toggle("sw8"),
];

fn parse(t: &toml::Table, c: &Component) -> Result<Box<dyn PartModel>, String> {
    let p: Params = part::params(t)?;
    if let Some(v) = p.closed_ohm {
        part::positive("closed_ohm", v, 1e6)?;
    }
    if let Some(v) = p.open_ohm {
        part::positive("open_ohm", v, 1e15)?;
    }
    let names: Vec<String> = (1..=8)
        .map(|i| format!("a{i}"))
        .chain((1..=8).map(|i| format!("b{i}")))
        .collect();
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    part::require_pins(c, "dip_switch_8", &refs)?;
    let mut pairs = [(0, 0); 8];
    for (i, pair) in pairs.iter_mut().enumerate() {
        *pair = (
            part::pin_index(c, &format!("a{}", i + 1))?,
            part::pin_index(c, &format!("b{}", i + 1))?,
        );
    }
    Ok(Box::new(Dip {
        pairs,
        closed_ohm: p.closed_ohm,
        open_ohm: p.open_ohm,
    }))
}

impl PartModel for Dip {
    fn inputs(&self) -> &'static [InputSpec] {
        INPUTS
    }
    fn stamp(&self, nodes: &[usize], inp: &Inputs, o: &SolverOptions, out: &mut Vec<Element>) {
        let on_ohm = self.closed_ohm.unwrap_or(o.button_closed_ohm);
        let off_ohm = self.open_ohm.unwrap_or(o.button_open_ohm);
        for (spec, (a, b)) in INPUTS.iter().zip(self.pairs) {
            out.push(Element::Switch {
                a: nodes[a],
                b: nodes[b],
                on_ohm,
                off_ohm,
                control: SwitchControl::Closed(inp.get(spec.name).is_some_and(|v| *v >= 0.5)),
            });
        }
    }
}
