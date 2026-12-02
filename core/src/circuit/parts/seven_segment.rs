//! 7-segment digit: eight independent LED segments (`a`..`g`, `dp`) sharing one common pin
//! (`com1` and `com2`, joined). `common = "cathode"` lights a segment when its pin is above the
//! common; `"anode"` when the common is above the pin. Outputs `seg_<name>` = clamp(I / max).
//! The 4-digit part (`seven_segment_4digit.rs`) reuses [`Params`] and the segment helpers.
use crate::circuit::component::{Component, LedColor};
use crate::circuit::part::{self, Inputs, Outputs, PartModel, PartType};
use crate::circuit::solver::{Element, Solution, SolverOptions};
use serde::Deserialize;

pub static PART: PartType = PartType {
    type_name: "seven_segment",
    parse,
};

/// Segment names in stamping order.
pub const SEGMENTS: [&str; 8] = ["a", "b", "c", "d", "e", "f", "g", "dp"];

#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Common {
    Cathode,
    Anode,
}

fn default_common() -> Common {
    Common::Cathode
}
fn default_color() -> LedColor {
    LedColor::Red
}
fn default_max_current_ma() -> f64 {
    20.0
}
fn default_series_ohm() -> f64 {
    1.0
}

/// `[behavior]` keys shared by the single digit and the 4-digit display.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Params {
    #[serde(default = "default_common")]
    pub common: Common,
    #[serde(default = "default_color")]
    pub color: LedColor,
    pub forward_voltage_v: Option<f64>,
    #[serde(default = "default_max_current_ma")]
    pub max_current_ma: f64,
    #[serde(default = "default_series_ohm")]
    pub series_resistance_ohm: f64,
}

/// Validated diode numbers of one segment.
#[derive(Clone, Copy)]
pub struct Seg {
    pub common: Common,
    pub vf: f64,
    pub rs: f64,
    pub max_ma: f64,
}

impl Seg {
    pub fn from_params(p: &Params) -> Result<Seg, String> {
        let vf = p
            .forward_voltage_v
            .unwrap_or(p.color.default_forward_voltage_v());
        if !(0.5..=5.0).contains(&vf) {
            return Err("forward_voltage_v must be within 0.5..=5.0".into());
        }
        if !(p.max_current_ma.is_finite() && p.max_current_ma > 0.0) {
            return Err("max_current_ma must be positive".into());
        }
        if p.max_current_ma > 10_000.0 {
            return Err("max_current_ma must be at most 10000".into());
        }
        part::positive("series_resistance_ohm", p.series_resistance_ohm, 1e6)?;
        Ok(Seg {
            common: p.common,
            vf,
            rs: p.series_resistance_ohm,
            max_ma: p.max_current_ma,
        })
    }

    /// (anode, cathode) nodes of a segment on node `seg` with the digit's common on node `com`.
    fn ends(&self, seg: usize, com: usize) -> (usize, usize) {
        match self.common {
            Common::Cathode => (seg, com),
            Common::Anode => (com, seg),
        }
    }

    /// LED element for a segment.
    pub fn element(&self, seg: usize, com: usize) -> Element {
        let (anode, cathode) = self.ends(seg, com);
        Element::Led {
            anode,
            cathode,
            vf: self.vf,
            rs: self.rs,
        }
    }

    /// Brightness 0..=1 from the node voltages (the same piecewise-linear law as the solver).
    pub fn brightness(&self, seg: usize, com: usize, sol: &Solution) -> f64 {
        let (a, k) = self.ends(seg, com);
        let d = sol.voltages[a] - sol.voltages[k];
        let ma = ((d - self.vf) / self.rs * 1e3).max(0.0);
        (ma / self.max_ma).clamp(0.0, 1.0)
    }
}

/// Require exactly the pins `names` (any order, no extras).
pub fn require_pin_set(c: &Component, what: &str, names: &[&str]) -> Result<(), String> {
    if c.pins.len() != names.len() {
        return Err(format!(
            "{what} needs exactly {} pins, found {}",
            names.len(),
            c.pins.len()
        ));
    }
    for n in names {
        part::pin_index(c, n)?;
    }
    Ok(())
}

struct Digit {
    seg: Seg,
    pins: [usize; 8],
    com: [usize; 2],
}

fn parse(t: &toml::Table, c: &Component) -> Result<Box<dyn PartModel>, String> {
    let p: Params = part::params(t)?;
    let mut names: Vec<&str> = SEGMENTS.to_vec();
    names.extend(["com1", "com2"]);
    require_pin_set(c, "seven_segment", &names)?;
    let mut pins = [0usize; 8];
    for (i, n) in SEGMENTS.iter().enumerate() {
        pins[i] = part::pin_index(c, n)?;
    }
    Ok(Box::new(Digit {
        seg: Seg::from_params(&p)?,
        pins,
        com: [part::pin_index(c, "com1")?, part::pin_index(c, "com2")?],
    }))
}

impl PartModel for Digit {
    fn merged_pins(&self) -> Vec<(usize, usize)> {
        vec![(self.com[0], self.com[1])]
    }
    fn stamp(&self, nodes: &[usize], _: &Inputs, _: &SolverOptions, out: &mut Vec<Element>) {
        for &p in &self.pins {
            out.push(self.seg.element(nodes[p], nodes[self.com[0]]));
        }
    }
    fn outputs(&self, _: f64, nodes: &[usize], sol: &Solution, out: &mut Outputs) {
        for (i, n) in SEGMENTS.iter().enumerate() {
            let b = self
                .seg
                .brightness(nodes[self.pins[i]], nodes[self.com[0]], sol);
            out.insert(format!("seg_{n}"), b);
        }
    }
}
