//! Rotary encoder module (KY-040 style): pins `clk`, `dt`, `sw`, `vcc`, `gnd`. K5 timed part.
//!
//! Each line has a 10 kohm pull-up to `vcc` and a contact to ground (A = `clk`, B = `dt`; rest
//! state is both high). Input `position` (integer 0..=100, default 50): every change by n makes
//! |n| detents; each detent is one full quadrature cycle of four transitions `step_us` apart
//! (default 1000 us, so 4 ms of simulation time per detent, independent of wall clock and the
//! speed slider). Clockwise (position rising): A falls first, `11 -> 01 -> 00 -> 10 -> 11` as
//! (A,B). Counter-clockwise: `11 -> 10 -> 00 -> 01 -> 11`. Input `pressed` closes `sw` to ground.
//! Lines are present only while `vcc - gnd` is at least 2 V. Outputs: `a`, `b`, `sw` (0/1),
//! `position`, `detents`.
use crate::circuit::component::Component;
use crate::circuit::part::{
    self, us_to_cycles, InputKind, InputSpec, Inputs, Outputs, PartModel, PartType,
};
use crate::circuit::solver::{Element, SolverOptions, Supply};
use serde::Deserialize;
use std::collections::VecDeque;

pub static PART: PartType = PartType {
    type_name: "rotary_encoder",
    parse,
};

const MIN_SUPPLY_V: f64 = 2.0;
const PULLUP_OHM: f64 = 10e3;
const CONTACT_OHM: f64 = 100.0;
/// Most queued transitions (64 detents); further turning is dropped.
const MAX_QUEUE: usize = 256;
/// Transitions of one detent for a step up: (A, B).
const CW: [(bool, bool); 4] = [(false, true), (false, false), (true, false), (true, true)];
const CCW: [(bool, bool); 4] = [(true, false), (false, false), (false, true), (true, true)];

const INPUTS: &[InputSpec] = &[
    InputSpec {
        name: "position",
        kind: InputKind::Choice(101),
        default: 50.0,
    },
    InputSpec {
        name: "pressed",
        kind: InputKind::Momentary,
        default: 0.0,
    },
];

fn d_detents() -> u32 {
    20
}
fn d_step() -> f64 {
    1000.0
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Params {
    #[serde(default = "d_detents")]
    detents: u32,
    #[serde(default = "d_step")]
    step_us: f64,
}

struct Encoder {
    clk: usize,
    dt: usize,
    sw: usize,
    vcc: usize,
    gnd: usize,
    detents: u32,
    step: u64,
    pos: f64,
    a: bool,
    b: bool,
    queue: VecDeque<(u64, bool, bool)>,
}

fn parse(t: &toml::Table, c: &Component) -> Result<Box<dyn PartModel>, String> {
    let p: Params = part::params(t)?;
    part::require_pins(c, "rotary_encoder", &["clk", "dt", "sw", "vcc", "gnd"])?;
    part::positive("step_us", p.step_us, 1e5)?;
    if p.detents == 0 || p.detents > 360 {
        return Err("detents must be 1..=360".into());
    }
    Ok(Box::new(Encoder {
        clk: part::pin_index(c, "clk")?,
        dt: part::pin_index(c, "dt")?,
        sw: part::pin_index(c, "sw")?,
        vcc: part::pin_index(c, "vcc")?,
        gnd: part::pin_index(c, "gnd")?,
        detents: p.detents,
        step: us_to_cycles(p.step_us).max(1),
        pos: INPUTS[0].default,
        a: true,
        b: true,
        queue: VecDeque::new(),
    }))
}

impl PartModel for Encoder {
    fn inputs(&self) -> &'static [InputSpec] {
        INPUTS
    }
    fn timed_capable(&self) -> bool {
        true
    }
    fn timed_now(&self, _: &Inputs) -> bool {
        !self.queue.is_empty()
    }
    fn on_input(&mut self, name: &str, value: f64, t: u64) {
        if name != "position" {
            return;
        }
        let n = (value - self.pos).round() as i64;
        self.pos = value;
        let seq = if n > 0 { &CW } else { &CCW };
        let mut at = self.queue.back().map_or(t, |q| q.0.max(t));
        for _ in 0..n.unsigned_abs() {
            if self.queue.len() + 4 > MAX_QUEUE {
                break;
            }
            for &(a, b) in seq {
                at += self.step;
                self.queue.push_back((at, a, b));
            }
        }
    }
    fn stamp(&self, nodes: &[usize], inp: &Inputs, _: &SolverOptions, out: &mut Vec<Element>) {
        let supply = Some(Supply {
            pos: nodes[self.vcc],
            neg: nodes[self.gnd],
            min_v: MIN_SUPPLY_V,
        });
        out.push(Element::Resistor {
            a: nodes[self.vcc],
            b: nodes[self.gnd],
            ohm: 1e6,
        });
        let pressed = inp.get("pressed").is_some_and(|v| *v >= 0.5);
        for (pin, high) in [(self.clk, self.a), (self.dt, self.b), (self.sw, !pressed)] {
            // High is the pull-up to the part's own VCC, low the contact to GND.
            out.push(Element::Source {
                node: nodes[pin],
                reference: if high { nodes[self.vcc] } else { nodes[self.gnd] },
                volts: 0.0,
                ohm: if high { PULLUP_OHM } else { CONTACT_OHM },
                supply,
            });
        }
    }
    fn next_event(&self) -> Option<u64> {
        self.queue.front().map(|q| q.0)
    }
    fn fire(&mut self, t: u64) -> bool {
        let before = (self.a, self.b);
        while let Some(&(at, a, b)) = self.queue.front() {
            if at > t {
                break;
            }
            self.a = a;
            self.b = b;
            self.queue.pop_front();
        }
        before != (self.a, self.b)
    }
    fn timed_outputs(&self, out: &mut Outputs) {
        out.insert("a".into(), f64::from(u8::from(self.a)));
        out.insert("b".into(), f64::from(u8::from(self.b)));
        out.insert("position".into(), self.pos);
        out.insert("detents".into(), f64::from(self.detents));
    }
}
