//! RGB LED: three LED junctions sharing one common pin. Pins in order: `r`, `common`, `g`, `b`
//! (the usual 5 mm order). `common = "cathode"` (default): the common pin goes to ground and each
//! colour pin is an anode. `common = "anode"`: the common pin goes to the supply and each colour
//! pin is a cathode. Outputs: `brightness_r`, `brightness_g`, `brightness_b` (0..1, current over
//! `max_current_ma`) and `brightness` (the brightest channel).
use crate::circuit::component::Component;
use crate::circuit::part::{self, Inputs, Outputs, PartModel, PartType};
use crate::circuit::solver::{Element, Solution, SolverOptions};
use serde::Deserialize;

pub static PART: PartType = PartType {
    type_name: "rgb-led",
    parse,
};

const MAX_CURRENT_MA: f64 = 10_000.0;
const MAX_SERIES_OHM: f64 = 1e6;

#[derive(Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Common {
    Cathode,
    Anode,
}

fn default_common() -> Common {
    Common::Cathode
}
fn default_vf_r() -> f64 {
    2.0
}
fn default_vf_gb() -> f64 {
    3.0
}
fn default_max_current_ma() -> f64 {
    20.0
}
fn default_series_ohm() -> f64 {
    1.0
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Params {
    #[serde(default = "default_common")]
    common: Common,
    #[serde(default = "default_vf_r")]
    forward_voltage_r_v: f64,
    #[serde(default = "default_vf_gb")]
    forward_voltage_g_v: f64,
    #[serde(default = "default_vf_gb")]
    forward_voltage_b_v: f64,
    #[serde(default = "default_max_current_ma")]
    max_current_ma: f64,
    #[serde(default = "default_series_ohm")]
    series_resistance_ohm: f64,
}

struct RgbLed {
    common: Common,
    /// Pin index of the common pin, then of r, g, b.
    com: usize,
    ch: [usize; 3],
    vf: [f64; 3],
    rs: f64,
    max_ma: f64,
}

/// Current (mA) through a piecewise-linear LED junction from the solved node voltages.
pub fn junction_ma(sol: &Solution, anode: usize, cathode: usize, vf: f64, rs: f64) -> f64 {
    (((sol.voltages[anode] - sol.voltages[cathode] - vf) / rs) * 1e3).max(0.0)
}

fn parse(t: &toml::Table, c: &Component) -> Result<Box<dyn PartModel>, String> {
    let p: Params = part::params(t)?;
    part::require_pins(c, "rgb-led", &["r", "common", "g", "b"])?;
    for (name, vf) in [
        ("forward_voltage_r_v", p.forward_voltage_r_v),
        ("forward_voltage_g_v", p.forward_voltage_g_v),
        ("forward_voltage_b_v", p.forward_voltage_b_v),
    ] {
        if !(0.5..=5.0).contains(&vf) {
            return Err(format!("{name} must be within 0.5..=5.0"));
        }
    }
    part::positive("max_current_ma", p.max_current_ma, MAX_CURRENT_MA)?;
    part::positive(
        "series_resistance_ohm",
        p.series_resistance_ohm,
        MAX_SERIES_OHM,
    )?;
    Ok(Box::new(RgbLed {
        common: p.common,
        com: part::pin_index(c, "common")?,
        ch: [
            part::pin_index(c, "r")?,
            part::pin_index(c, "g")?,
            part::pin_index(c, "b")?,
        ],
        vf: [
            p.forward_voltage_r_v,
            p.forward_voltage_g_v,
            p.forward_voltage_b_v,
        ],
        rs: p.series_resistance_ohm,
        max_ma: p.max_current_ma,
    }))
}

impl RgbLed {
    /// (anode pin, cathode pin) of channel `i`.
    fn junction(&self, i: usize) -> (usize, usize) {
        match self.common {
            Common::Cathode => (self.ch[i], self.com),
            Common::Anode => (self.com, self.ch[i]),
        }
    }
}

impl PartModel for RgbLed {
    fn stamp(&self, nodes: &[usize], _: &Inputs, _: &SolverOptions, out: &mut Vec<Element>) {
        for i in 0..3 {
            let (a, k) = self.junction(i);
            out.push(Element::Led {
                anode: nodes[a],
                cathode: nodes[k],
                vf: self.vf[i],
                rs: self.rs,
            });
        }
    }
    fn outputs(&self, _ma: f64, nodes: &[usize], sol: &Solution, out: &mut Outputs) {
        let mut top = 0.0_f64;
        for (i, name) in ["brightness_r", "brightness_g", "brightness_b"]
            .into_iter()
            .enumerate()
        {
            let (a, k) = self.junction(i);
            let ma = junction_ma(sol, nodes[a], nodes[k], self.vf[i], self.rs);
            let b = (ma / self.max_ma).clamp(0.0, 1.0);
            top = top.max(b);
            out.insert(name.into(), b);
        }
        out.insert("brightness".into(), top);
    }
}
