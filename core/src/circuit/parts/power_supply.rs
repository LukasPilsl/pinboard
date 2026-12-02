//! Bench power supply: pins `plus`, `minus`. A floating voltage source whose set voltage is the
//! input `voltage` (slider 0..1) times `max_voltage_v`, behind a small `output_ohm`. No current
//! limit. Default 5 V. Output `volts` is the terminal voltage.
use crate::circuit::component::Component;
use crate::circuit::part::{self, InputKind, InputSpec, Inputs, Outputs, PartModel, PartType};
use crate::circuit::solver::{Element, Solution, SolverOptions};
use serde::Deserialize;

pub static PART: PartType = PartType {
    type_name: "power_supply",
    parse,
};

const DEFAULT_MAX_V: f64 = 12.0;
const DEFAULT_SET_V: f64 = 5.0;

fn default_max() -> f64 {
    DEFAULT_MAX_V
}
fn default_ohm() -> f64 {
    0.05
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Params {
    #[serde(default = "default_max")]
    max_voltage_v: f64,
    #[serde(default = "default_ohm")]
    output_ohm: f64,
}

struct Supply {
    plus: usize,
    minus: usize,
    max_v: f64,
    ohm: f64,
}

const INPUTS: &[InputSpec] = &[InputSpec {
    name: "voltage",
    kind: InputKind::Slider,
    default: DEFAULT_SET_V / DEFAULT_MAX_V,
}];

fn parse(t: &toml::Table, c: &Component) -> Result<Box<dyn PartModel>, String> {
    let p: Params = part::params(t)?;
    part::require_pins(c, "power_supply", &["plus", "minus"])?;
    if !(p.max_voltage_v.is_finite() && (1.0..=60.0).contains(&p.max_voltage_v)) {
        return Err("max_voltage_v must be within 1.0..=60.0".into());
    }
    if !(p.output_ohm.is_finite() && (1e-3..=100.0).contains(&p.output_ohm)) {
        return Err("output_ohm must be within 0.001..=100".into());
    }
    Ok(Box::new(Supply {
        plus: part::pin_index(c, "plus")?,
        minus: part::pin_index(c, "minus")?,
        max_v: p.max_voltage_v,
        ohm: p.output_ohm,
    }))
}

impl Supply {
    fn set_volts(&self, inp: &Inputs) -> f64 {
        let s = inp
            .get("voltage")
            .copied()
            .filter(|v| v.is_finite())
            .unwrap_or(INPUTS[0].default);
        s.clamp(0.0, 1.0) * self.max_v
    }
}

impl PartModel for Supply {
    fn inputs(&self) -> &'static [InputSpec] {
        INPUTS
    }
    fn stamp(&self, nodes: &[usize], inp: &Inputs, _: &SolverOptions, out: &mut Vec<Element>) {
        out.push(Element::Battery {
            pos: nodes[self.plus],
            neg: nodes[self.minus],
            volts: self.set_volts(inp),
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
