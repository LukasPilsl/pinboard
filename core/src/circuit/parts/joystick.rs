//! Analog thumb joystick module: pins `gnd`, `vcc`, `vrx`, `vry`, `sw`. Each axis is a potentiometer
//! of `resistance_ohm` between `vcc` and `gnd` with its wiper on `vrx` / `vry`. Inputs `x`, `y`
//! (0..1, 0.5 = centred; x: 0 left, 1 right; y: 0 up, 1 down) and `sw` (push button, joins `sw` to
//! `gnd` while 1).
use crate::circuit::component::Component;
use crate::circuit::part::{self, InputKind, InputSpec, Inputs, PartModel, PartType};
use crate::circuit::solver::{Element, SolverOptions, SwitchControl};
use serde::Deserialize;

pub static PART: PartType = PartType {
    type_name: "joystick",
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

struct Joystick {
    gnd: usize,
    vcc: usize,
    vrx: usize,
    vry: usize,
    sw: usize,
    ohm: f64,
}

const INPUTS: &[InputSpec] = &[
    InputSpec {
        name: "x",
        kind: InputKind::Slider,
        default: 0.5,
    },
    InputSpec {
        name: "y",
        kind: InputKind::Slider,
        default: 0.5,
    },
    InputSpec {
        name: "sw",
        kind: InputKind::Momentary,
        default: 0.0,
    },
];

fn parse(t: &toml::Table, c: &Component) -> Result<Box<dyn PartModel>, String> {
    let p: Params = part::params(t)?;
    part::require_pins(c, "joystick", &["gnd", "vcc", "vrx", "vry", "sw"])?;
    part::positive("resistance_ohm", p.resistance_ohm, MAX_OHM)?;
    Ok(Box::new(Joystick {
        gnd: part::pin_index(c, "gnd")?,
        vcc: part::pin_index(c, "vcc")?,
        vrx: part::pin_index(c, "vrx")?,
        vry: part::pin_index(c, "vry")?,
        sw: part::pin_index(c, "sw")?,
        ohm: p.resistance_ohm,
    }))
}

impl Joystick {
    fn axis(&self, nodes: &[usize], wiper: usize, pos: f64, out: &mut Vec<Element>) {
        out.push(Element::Resistor {
            a: nodes[self.vcc],
            b: nodes[wiper],
            ohm: ((1.0 - pos) * self.ohm).max(MIN_OHM),
        });
        out.push(Element::Resistor {
            a: nodes[wiper],
            b: nodes[self.gnd],
            ohm: (pos * self.ohm).max(MIN_OHM),
        });
    }
}

impl PartModel for Joystick {
    fn inputs(&self) -> &'static [InputSpec] {
        INPUTS
    }
    fn stamp(&self, nodes: &[usize], inp: &Inputs, o: &SolverOptions, out: &mut Vec<Element>) {
        let axis = |name: &str| {
            inp.get(name)
                .copied()
                .filter(|v| v.is_finite())
                .map_or(0.5, |v| v.clamp(0.0, 1.0))
        };
        self.axis(nodes, self.vrx, axis("x"), out);
        self.axis(nodes, self.vry, axis("y"), out);
        out.push(Element::Switch {
            a: nodes[self.sw],
            b: nodes[self.gnd],
            on_ohm: o.button_closed_ohm,
            off_ohm: o.button_open_ohm,
            control: SwitchControl::Closed(inp.get("sw").is_some_and(|v| *v >= 0.5)),
        });
    }
}
