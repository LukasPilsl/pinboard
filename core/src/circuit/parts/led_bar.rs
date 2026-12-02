//! LED bar graph: ten independent LED segments, DIP style. Pins in order: `a1`..`a10` (anodes),
//! then `k1`..`k10` (cathodes); segment `n` runs from `an` to `kn`. Outputs: `brightness_1`..
//! `brightness_10` (0..1, current over `max_current_ma`) and `brightness` (the brightest segment).
use crate::circuit::component::{Component, LedColor};
use crate::circuit::part::{self, Inputs, Outputs, PartModel, PartType};
use crate::circuit::solver::{Element, Solution, SolverOptions};
use serde::Deserialize;

pub static PART: PartType = PartType {
    type_name: "led-bar",
    parse,
};

const SEGMENTS: usize = 10;
const MAX_CURRENT_MA: f64 = 10_000.0;
const MAX_SERIES_OHM: f64 = 1e6;

fn default_max_current_ma() -> f64 {
    20.0
}
fn default_series_ohm() -> f64 {
    1.0
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Params {
    color: LedColor,
    forward_voltage_v: Option<f64>,
    #[serde(default = "default_max_current_ma")]
    max_current_ma: f64,
    #[serde(default = "default_series_ohm")]
    series_resistance_ohm: f64,
}

struct LedBar {
    /// Pin indices of (anode, cathode) per segment.
    seg: Vec<(usize, usize)>,
    vf: f64,
    rs: f64,
    max_ma: f64,
}

fn parse(t: &toml::Table, c: &Component) -> Result<Box<dyn PartModel>, String> {
    let p: Params = part::params(t)?;
    let names: Vec<String> = (1..=SEGMENTS)
        .map(|n| format!("a{n}"))
        .chain((1..=SEGMENTS).map(|n| format!("k{n}")))
        .collect();
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    part::require_pins(c, "led-bar", &refs)?;
    let vf = p
        .forward_voltage_v
        .unwrap_or(p.color.default_forward_voltage_v());
    if !(0.5..=5.0).contains(&vf) {
        return Err("forward_voltage_v must be within 0.5..=5.0".into());
    }
    part::positive("max_current_ma", p.max_current_ma, MAX_CURRENT_MA)?;
    part::positive(
        "series_resistance_ohm",
        p.series_resistance_ohm,
        MAX_SERIES_OHM,
    )?;
    let seg = (1..=SEGMENTS)
        .map(|n| {
            Ok((
                part::pin_index(c, &format!("a{n}"))?,
                part::pin_index(c, &format!("k{n}"))?,
            ))
        })
        .collect::<Result<Vec<_>, String>>()?;
    Ok(Box::new(LedBar {
        seg,
        vf,
        rs: p.series_resistance_ohm,
        max_ma: p.max_current_ma,
    }))
}

impl PartModel for LedBar {
    fn stamp(&self, nodes: &[usize], _: &Inputs, _: &SolverOptions, out: &mut Vec<Element>) {
        for &(a, k) in &self.seg {
            out.push(Element::Led {
                anode: nodes[a],
                cathode: nodes[k],
                vf: self.vf,
                rs: self.rs,
            });
        }
    }
    fn outputs(&self, _ma: f64, nodes: &[usize], sol: &Solution, out: &mut Outputs) {
        let mut top = 0.0_f64;
        for (i, &(a, k)) in self.seg.iter().enumerate() {
            let ma = super::rgb_led::junction_ma(sol, nodes[a], nodes[k], self.vf, self.rs);
            let b = (ma / self.max_ma).clamp(0.0, 1.0);
            top = top.max(b);
            out.insert(format!("brightness_{}", i + 1), b);
        }
        out.insert("brightness".into(), top);
    }
}
