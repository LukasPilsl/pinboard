//! 4x4 membrane keypad: pins `r1`..`r4`, `c1`..`c4`. Input `key_rRcC` = 1 joins row R to column C.
//! Each key is its own switch, so keys held together behave as wired (a ghost path appears
//! naturally when three keys of a rectangle are down; nothing extra is modelled).
//! Optional `closed_ohm` / `open_ohm` override the solver's button resistances.
use crate::circuit::component::Component;
use crate::circuit::part::{self, InputKind, InputSpec, Inputs, PartModel, PartType};
use crate::circuit::solver::{Element, SolverOptions, SwitchControl};
use serde::Deserialize;

pub static PART: PartType = PartType {
    type_name: "keypad_4x4",
    parse,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Params {
    closed_ohm: Option<f64>,
    open_ohm: Option<f64>,
}

struct Keypad {
    rows: [usize; 4],
    cols: [usize; 4],
    closed_ohm: Option<f64>,
    open_ohm: Option<f64>,
}

const fn key(name: &'static str) -> InputSpec {
    InputSpec {
        name,
        kind: InputKind::Momentary,
        default: 0.0,
    }
}

/// Row-major: index = 4 * (r - 1) + (c - 1).
const INPUTS: &[InputSpec] = &[
    key("key_r1c1"),
    key("key_r1c2"),
    key("key_r1c3"),
    key("key_r1c4"),
    key("key_r2c1"),
    key("key_r2c2"),
    key("key_r2c3"),
    key("key_r2c4"),
    key("key_r3c1"),
    key("key_r3c2"),
    key("key_r3c3"),
    key("key_r3c4"),
    key("key_r4c1"),
    key("key_r4c2"),
    key("key_r4c3"),
    key("key_r4c4"),
];

fn parse(t: &toml::Table, c: &Component) -> Result<Box<dyn PartModel>, String> {
    let p: Params = part::params(t)?;
    if let Some(v) = p.closed_ohm {
        part::positive("closed_ohm", v, 1e6)?;
    }
    if let Some(v) = p.open_ohm {
        part::positive("open_ohm", v, 1e15)?;
    }
    part::require_pins(
        c,
        "keypad_4x4",
        &["r1", "r2", "r3", "r4", "c1", "c2", "c3", "c4"],
    )?;
    let mut rows = [0; 4];
    let mut cols = [0; 4];
    for i in 0..4 {
        rows[i] = part::pin_index(c, &format!("r{}", i + 1))?;
        cols[i] = part::pin_index(c, &format!("c{}", i + 1))?;
    }
    Ok(Box::new(Keypad {
        rows,
        cols,
        closed_ohm: p.closed_ohm,
        open_ohm: p.open_ohm,
    }))
}

impl PartModel for Keypad {
    fn inputs(&self) -> &'static [InputSpec] {
        INPUTS
    }
    fn stamp(&self, nodes: &[usize], inp: &Inputs, o: &SolverOptions, out: &mut Vec<Element>) {
        let on_ohm = self.closed_ohm.unwrap_or(o.button_closed_ohm);
        let off_ohm = self.open_ohm.unwrap_or(o.button_open_ohm);
        for (k, spec) in INPUTS.iter().enumerate() {
            out.push(Element::Switch {
                a: nodes[self.rows[k / 4]],
                b: nodes[self.cols[k % 4]],
                on_ohm,
                off_ohm,
                control: SwitchControl::Closed(inp.get(spec.name).is_some_and(|v| *v >= 0.5)),
            });
        }
    }
}
