//! Latching switch. Two pins `a`, `b`: SPST, closed when input `position` = 1.
//! Three pins `com`, `a`, `b`: SPDT, `com` joins `a` at position 0 and `b` at position 1.
//! Optional `closed_ohm` / `open_ohm` override the solver's button resistances.
use crate::circuit::component::Component;
use crate::circuit::part::{self, InputKind, InputSpec, Inputs, PartModel, PartType};
use crate::circuit::solver::{Element, SolverOptions, SwitchControl};
use serde::Deserialize;

pub static PART: PartType = PartType {
    type_name: "switch",
    parse,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Params {
    closed_ohm: Option<f64>,
    open_ohm: Option<f64>,
}

struct Switch {
    com: usize,
    a: usize,
    /// Present for SPDT.
    b: Option<usize>,
    closed_ohm: Option<f64>,
    open_ohm: Option<f64>,
}

const INPUTS: &[InputSpec] = &[InputSpec {
    name: "position",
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
    let (com, a, b) = if c.pins.len() == 3 {
        part::require_pins(c, "switch", &["com", "a", "b"])?;
        (
            part::pin_index(c, "com")?,
            part::pin_index(c, "a")?,
            Some(part::pin_index(c, "b")?),
        )
    } else {
        part::require_pins(c, "switch", &["a", "b"])?;
        (part::pin_index(c, "a")?, part::pin_index(c, "b")?, None)
    };
    Ok(Box::new(Switch {
        com,
        a,
        b,
        closed_ohm: p.closed_ohm,
        open_ohm: p.open_ohm,
    }))
}

impl PartModel for Switch {
    fn inputs(&self) -> &'static [InputSpec] {
        INPUTS
    }
    fn stamp(&self, nodes: &[usize], inp: &Inputs, o: &SolverOptions, out: &mut Vec<Element>) {
        let pos = inp.get("position").is_some_and(|v| *v >= 0.5);
        let on_ohm = self.closed_ohm.unwrap_or(o.button_closed_ohm);
        let off_ohm = self.open_ohm.unwrap_or(o.button_open_ohm);
        let mut sw = |x: usize, closed: bool| {
            out.push(Element::Switch {
                a: nodes[self.com],
                b: nodes[x],
                on_ohm,
                off_ohm,
                control: SwitchControl::Closed(closed),
            });
        };
        match self.b {
            // SPST: `com` is pin a, `a` is pin b; closed at position 1.
            None => sw(self.a, pos),
            Some(b) => {
                sw(self.a, !pos);
                sw(b, pos);
            }
        }
    }
}
