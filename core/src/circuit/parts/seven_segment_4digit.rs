//! 4-digit multiplexed 7-segment display: segment pins `a`..`g`, `dp` are shared by all digits;
//! each digit has its own common `d1`..`d4`. A segment of digit n lights only while its pin and
//! the digit's common differ by more than the forward voltage (`common = "cathode"|"anode"`).
//! Outputs `d<n>_<seg>` (for example `d2_dp`) = clamp(I / max); the engine averages part outputs
//! over each snapshot slice, so a multiplexed sketch reads as a steady duty.
use super::seven_segment::{require_pin_set, Params, Seg, SEGMENTS};
use crate::circuit::component::Component;
use crate::circuit::part::{self, Inputs, Outputs, PartModel, PartType};
use crate::circuit::solver::{Element, Solution, SolverOptions};

pub static PART: PartType = PartType {
    type_name: "seven_segment_4digit",
    parse,
};

const DIGITS: [&str; 4] = ["d1", "d2", "d3", "d4"];

struct Display {
    seg: Seg,
    pins: [usize; 8],
    coms: [usize; 4],
}

fn parse(t: &toml::Table, c: &Component) -> Result<Box<dyn PartModel>, String> {
    let p: Params = part::params(t)?;
    let mut names: Vec<&str> = SEGMENTS.to_vec();
    names.extend(DIGITS);
    require_pin_set(c, "seven_segment_4digit", &names)?;
    let mut pins = [0usize; 8];
    for (i, n) in SEGMENTS.iter().enumerate() {
        pins[i] = part::pin_index(c, n)?;
    }
    let mut coms = [0usize; 4];
    for (i, n) in DIGITS.iter().enumerate() {
        coms[i] = part::pin_index(c, n)?;
    }
    Ok(Box::new(Display {
        seg: Seg::from_params(&p)?,
        pins,
        coms,
    }))
}

impl PartModel for Display {
    fn stamp(&self, nodes: &[usize], _: &Inputs, _: &SolverOptions, out: &mut Vec<Element>) {
        for &com in &self.coms {
            for &p in &self.pins {
                out.push(self.seg.element(nodes[p], nodes[com]));
            }
        }
    }
    fn outputs(&self, _: f64, nodes: &[usize], sol: &Solution, out: &mut Outputs) {
        for (d, &com) in self.coms.iter().enumerate() {
            for (i, n) in SEGMENTS.iter().enumerate() {
                let b = self.seg.brightness(nodes[self.pins[i]], nodes[com], sol);
                out.insert(format!("d{}_{n}", d + 1), b);
            }
        }
    }
}
