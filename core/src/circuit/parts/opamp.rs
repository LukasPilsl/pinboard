//! Dual op-amp (K3), LM358 class, DIP-8: pins `out1`, `in1_minus`, `in1_plus`, `gnd`, `in2_plus`,
//! `in2_minus`, `out2`, `vcc` (any order). Both amplifiers share the supply pins. Each is a high-gain
//! differential VCVS (`gain`) behind `output_ohm`, clamped to [gnd + `low_drop_v`, vcc - `high_drop_v`]
//! (LM358: output reaches about Vcc - 1.5 V; `rail_to_rail = true` swaps in 0.05 V drops). The inputs draw
//! no current and there is no offset. The output stage is off (high impedance) while the supply is below
//! `min_supply_v`. The output current is limited to `source_limit_ma` (default 30) out of vcc and
//! `sink_limit_ma` (default 20) into gnd (constant-current beyond the limit). Outputs `out1_volts`, `out2_volts`.
use crate::circuit::component::Component;
use crate::circuit::part::{self, Inputs, Outputs, PartModel, PartType};
use crate::circuit::solver::{Element, Solution, SolverOptions};
use serde::Deserialize;

pub static PART: PartType = PartType {
    type_name: "opamp",
    parse,
};

fn default_gain() -> f64 {
    1e5
}
fn default_rout() -> f64 {
    50.0
}
fn default_hi() -> f64 {
    1.5
}
fn default_lo() -> f64 {
    0.02
}
fn default_min() -> f64 {
    3.0
}
fn default_source() -> f64 {
    30.0
}
fn default_sink() -> f64 {
    20.0
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Params {
    #[serde(default = "default_gain")]
    gain: f64,
    #[serde(default = "default_rout")]
    output_ohm: f64,
    #[serde(default = "default_hi")]
    high_drop_v: f64,
    #[serde(default = "default_lo")]
    low_drop_v: f64,
    #[serde(default = "default_min")]
    min_supply_v: f64,
    #[serde(default = "default_source")]
    source_limit_ma: f64,
    #[serde(default = "default_sink")]
    sink_limit_ma: f64,
    #[serde(default)]
    rail_to_rail: bool,
}

struct OpAmp {
    pins: [usize; 8],
    gain: f64,
    rout: f64,
    hi: f64,
    lo: f64,
    min: f64,
    source_a: f64,
    sink_a: f64,
}

const NAMES: [&str; 8] = [
    "out1",
    "in1_minus",
    "in1_plus",
    "gnd",
    "in2_plus",
    "in2_minus",
    "out2",
    "vcc",
];

fn parse(t: &toml::Table, c: &Component) -> Result<Box<dyn PartModel>, String> {
    let p: Params = part::params(t)?;
    part::require_pin_count(c, "opamp", 8)?;
    if !(p.gain.is_finite() && (100.0..=1e7).contains(&p.gain)) {
        return Err("gain must be within 100..=1e7".into());
    }
    part::positive("output_ohm", p.output_ohm, 1e5)?;
    if !(p.high_drop_v.is_finite() && (0.0..=5.0).contains(&p.high_drop_v)) {
        return Err("high_drop_v must be within 0..=5".into());
    }
    if !(p.low_drop_v.is_finite() && (0.0..=5.0).contains(&p.low_drop_v)) {
        return Err("low_drop_v must be within 0..=5".into());
    }
    if !(p.min_supply_v.is_finite()
        && (p.high_drop_v + p.low_drop_v + 0.1..=40.0).contains(&p.min_supply_v))
    {
        return Err("min_supply_v must exceed the two drops by 0.1 and be at most 40".into());
    }
    part::positive("source_limit_ma", p.source_limit_ma, 1e4)?;
    part::positive("sink_limit_ma", p.sink_limit_ma, 1e4)?;
    let mut pins = [0usize; 8];
    for (slot, name) in pins.iter_mut().zip(NAMES) {
        *slot = part::pin_index(c, name)?;
    }
    let (hi, lo) = if p.rail_to_rail {
        (0.05, 0.05)
    } else {
        (p.high_drop_v, p.low_drop_v)
    };
    Ok(Box::new(OpAmp {
        pins,
        gain: p.gain,
        rout: p.output_ohm,
        hi,
        lo,
        min: p.min_supply_v,
        source_a: p.source_limit_ma * 1e-3,
        sink_a: p.sink_limit_ma * 1e-3,
    }))
}

impl PartModel for OpAmp {
    fn stamp(&self, nodes: &[usize], _: &Inputs, _: &SolverOptions, out: &mut Vec<Element>) {
        let n = |i: usize| nodes[self.pins[i]];
        for (o, im, ip) in [(0, 1, 2), (6, 5, 4)] {
            out.push(Element::OpAmp {
                inp: n(ip),
                inn: n(im),
                out: n(o),
                vpos: n(7),
                vneg: n(3),
                gain: self.gain,
                rout: self.rout,
                drop_hi: self.hi,
                drop_lo: self.lo,
                min_supply: self.min,
                source_limit: self.source_a,
                sink_limit: self.sink_a,
            });
        }
    }
    fn outputs(&self, _: f64, nodes: &[usize], sol: &Solution, out: &mut Outputs) {
        out.insert("out1_volts".into(), sol.voltages[nodes[self.pins[0]]]);
        out.insert("out2_volts".into(), sol.voltages[nodes[self.pins[6]]]);
    }
}
