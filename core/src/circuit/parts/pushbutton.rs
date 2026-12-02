//! Momentary pushbutton: a1-a2 and b1-b2 are always joined; pressing joins side a to side b.
use crate::circuit::component::Component;
use crate::circuit::part::{self, InputKind, InputSpec, Inputs, PartModel, PartType};
use crate::circuit::solver::{Element, SolverOptions};
use serde::Deserialize;

pub static PART: PartType = PartType {
    type_name: "pushbutton",
    parse,
};

const MAX_BOUNCE_MS: f64 = 1_000.0;

fn default_true() -> bool {
    true
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Params {
    #[serde(default = "default_true")]
    normally_open: bool,
    #[serde(default)]
    bounce_ms: f64,
}

struct Button {
    a1: usize,
    a2: usize,
    b1: usize,
    b2: usize,
    normally_open: bool,
}

const INPUTS: &[InputSpec] = &[InputSpec {
    name: "pressed",
    kind: InputKind::Momentary,
    default: 0.0,
}];

fn parse(t: &toml::Table, c: &Component) -> Result<Box<dyn PartModel>, String> {
    let p: Params = part::params(t)?;
    part::require_pins(c, "pushbutton", &["a1", "a2", "b1", "b2"])?;
    if !p.bounce_ms.is_finite() || p.bounce_ms < 0.0 {
        return Err("bounce_ms must be >= 0".into());
    }
    if p.bounce_ms > MAX_BOUNCE_MS {
        return Err(format!("bounce_ms must be at most {MAX_BOUNCE_MS}"));
    }
    Ok(Box::new(Button {
        a1: part::pin_index(c, "a1")?,
        a2: part::pin_index(c, "a2")?,
        b1: part::pin_index(c, "b1")?,
        b2: part::pin_index(c, "b2")?,
        normally_open: p.normally_open,
    }))
}

impl PartModel for Button {
    fn inputs(&self) -> &'static [InputSpec] {
        INPUTS
    }
    fn merged_pins(&self) -> Vec<(usize, usize)> {
        vec![(self.a1, self.a2), (self.b1, self.b2)]
    }
    fn stamp(&self, nodes: &[usize], inp: &Inputs, o: &SolverOptions, out: &mut Vec<Element>) {
        let pressed = inp.get("pressed").is_some_and(|v| *v >= 0.5);
        let closed = pressed == self.normally_open;
        out.push(Element::Resistor {
            a: nodes[self.a1],
            b: nodes[self.b1],
            ohm: if closed {
                o.button_closed_ohm
            } else {
                o.button_open_ohm
            },
        });
    }
}
