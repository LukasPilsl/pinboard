//! Small hobby DC motor: pins `a`, `b`. Steady-state model without back-EMF: the armature is a
//! resistor. Outputs: `speed` = (V(a) - V(b)) / `rated_voltage_v` clamped to -1..=1 (sign is the
//! direction), and `rpm` = `speed` x `no_load_rpm`. Speed is proportional to voltage, no stall model.
use crate::circuit::component::Component;
use crate::circuit::part::{self, Inputs, Outputs, PartModel, PartType};
use crate::circuit::solver::{Element, Solution, SolverOptions};
use serde::Deserialize;

pub static PART: PartType = PartType {
    type_name: "dc_motor",
    parse,
};

const MAX_OHM: f64 = 1e6;

fn default_resistance_ohm() -> f64 {
    20.0
}
fn default_rated_voltage_v() -> f64 {
    6.0
}
fn default_no_load_rpm() -> f64 {
    10_000.0
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Params {
    #[serde(default = "default_resistance_ohm")]
    resistance_ohm: f64,
    #[serde(default = "default_rated_voltage_v")]
    rated_voltage_v: f64,
    #[serde(default = "default_no_load_rpm")]
    no_load_rpm: f64,
}

struct Motor {
    a: usize,
    b: usize,
    ohm: f64,
    rated_v: f64,
    rpm: f64,
}

fn parse(t: &toml::Table, c: &Component) -> Result<Box<dyn PartModel>, String> {
    let p: Params = part::params(t)?;
    part::require_pins(c, "dc_motor", &["a", "b"])?;
    part::positive("resistance_ohm", p.resistance_ohm, MAX_OHM)?;
    part::positive("rated_voltage_v", p.rated_voltage_v, 48.0)?;
    part::positive("no_load_rpm", p.no_load_rpm, 1e6)?;
    Ok(Box::new(Motor {
        a: part::pin_index(c, "a")?,
        b: part::pin_index(c, "b")?,
        ohm: p.resistance_ohm,
        rated_v: p.rated_voltage_v,
        rpm: p.no_load_rpm,
    }))
}

impl PartModel for Motor {
    fn stamp(&self, nodes: &[usize], _: &Inputs, _: &SolverOptions, out: &mut Vec<Element>) {
        out.push(Element::Resistor {
            a: nodes[self.a],
            b: nodes[self.b],
            ohm: self.ohm,
        });
    }
    fn outputs(&self, _: f64, nodes: &[usize], sol: &Solution, out: &mut Outputs) {
        let v = sol.voltages[nodes[self.a]] - sol.voltages[nodes[self.b]];
        let speed = (v / self.rated_v).clamp(-1.0, 1.0);
        out.insert("speed".into(), speed);
        out.insert("rpm".into(), speed * self.rpm);
    }
}
