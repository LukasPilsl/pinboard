//! TMP36 temperature sensor: `vcc`, `out`, `gnd`. `out` is a source of 0.5 V + 10 mV/degC
//! above `gnd` behind `output_ohm`, present only while vcc - gnd >= 2.7 V. A 100 kohm supply
//! load stands in for the 50 uA quiescent current. Input `temperature` is a slider 0..1 mapped
//! linearly to -40..125 degC (default 25 degC). Output `out_volts`.
use crate::circuit::component::Component;
use crate::circuit::part::{self, InputKind, InputSpec, Inputs, Outputs, PartModel, PartType};
use crate::circuit::solver::{Element, Solution, SolverOptions, Supply};
use serde::Deserialize;

pub static PART: PartType = PartType {
    type_name: "tmp36",
    parse,
};

pub const T_MIN_C: f64 = -40.0;
pub const T_MAX_C: f64 = 125.0;
const MIN_SUPPLY_V: f64 = 2.7;
const SUPPLY_LOAD_OHM: f64 = 100e3;

fn default_ohm() -> f64 {
    50.0
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Params {
    #[serde(default = "default_ohm")]
    output_ohm: f64,
}

struct Tmp36 {
    vcc: usize,
    out: usize,
    gnd: usize,
    ohm: f64,
}

const INPUTS: &[InputSpec] = &[InputSpec {
    name: "temperature",
    kind: InputKind::Slider,
    default: (25.0 - T_MIN_C) / (T_MAX_C - T_MIN_C),
}];

/// Temperature in degC for a slider value 0..1.
pub fn celsius(slider: f64) -> f64 {
    T_MIN_C + slider.clamp(0.0, 1.0) * (T_MAX_C - T_MIN_C)
}

fn parse(t: &toml::Table, c: &Component) -> Result<Box<dyn PartModel>, String> {
    let p: Params = part::params(t)?;
    part::require_pins(c, "tmp36", &["vcc", "out", "gnd"])?;
    part::positive("output_ohm", p.output_ohm, 1e6)?;
    Ok(Box::new(Tmp36 {
        vcc: part::pin_index(c, "vcc")?,
        out: part::pin_index(c, "out")?,
        gnd: part::pin_index(c, "gnd")?,
        ohm: p.output_ohm,
    }))
}

impl PartModel for Tmp36 {
    fn inputs(&self) -> &'static [InputSpec] {
        INPUTS
    }
    fn stamp(&self, nodes: &[usize], inp: &Inputs, _: &SolverOptions, out: &mut Vec<Element>) {
        let s = inp
            .get("temperature")
            .copied()
            .filter(|v| v.is_finite())
            .unwrap_or(INPUTS[0].default);
        out.push(Element::Source {
            node: nodes[self.out],
            reference: nodes[self.gnd],
            volts: 0.5 + 0.01 * celsius(s),
            ohm: self.ohm,
            supply: Some(Supply {
                pos: nodes[self.vcc],
                neg: nodes[self.gnd],
                min_v: MIN_SUPPLY_V,
            }),
        });
        out.push(Element::Resistor {
            a: nodes[self.vcc],
            b: nodes[self.gnd],
            ohm: SUPPLY_LOAD_OHM,
        });
    }
    fn outputs(&self, _: f64, nodes: &[usize], sol: &Solution, out: &mut Outputs) {
        out.insert("out_volts".into(), sol.voltages[nodes[self.out]]);
    }
}
