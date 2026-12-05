//! Momentary pushbutton: a1-a2 and b1-b2 are always joined; pressing joins side a to side b.
use crate::circuit::component::Component;
use crate::circuit::part::{
    self, next_rand, seed_of, us_to_cycles, InputKind, InputSpec, Inputs, PartModel, PartType,
};
use std::collections::VecDeque;
use crate::circuit::solver::{Element, SolverOptions};
use serde::Deserialize;

pub static PART: PartType = PartType {
    type_name: "pushbutton",
    parse,
};

const MAX_BOUNCE_MS: f64 = 1_000.0;

fn default_true() -> bool {
    true
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Params {
    #[serde(default = "default_true")]
    normally_open: bool,
    #[serde(default)]
    bounce_ms: f64,
}

struct Button {
    a1: usize,
    a2: usize,
    b1: usize,
    b2: usize,
    normally_open: bool,
    /// K5 contact bounce: `bounce_ms` from the TOML, or the `bounce_ms` input when above 0.
    param_ms: f64,
    input_ms: f64,
    rng: u64,
    /// Effective pressed state while a chatter is pending (else `pressed` is read from inputs).
    contact: bool,
    events: VecDeque<(u64, bool)>,
}

const INPUTS: &[InputSpec] = &[
    InputSpec {
        name: "pressed",
        kind: InputKind::Momentary,
        default: 0.0,
    },
    InputSpec {
        name: "bounce_ms",
        kind: InputKind::Choice(51),
        default: 0.0,
    },
];

fn parse(t: &toml::Table, c: &Component) -> Result<Box<dyn PartModel>, String> {
    let p: Params = part::params(t)?;
    part::require_pins(c, "pushbutton", &["a1", "a2", "b1", "b2"])?;
    if !p.bounce_ms.is_finite() || p.bounce_ms < 0.0 {
        return Err("bounce_ms must be >= 0".into());
    }
    if p.bounce_ms > MAX_BOUNCE_MS {
        return Err(format!("bounce_ms must be at most {MAX_BOUNCE_MS}"));
    }
    Ok(Box::new(Button {
        a1: part::pin_index(c, "a1")?,
        a2: part::pin_index(c, "a2")?,
        b1: part::pin_index(c, "b1")?,
        b2: part::pin_index(c, "b2")?,
        normally_open: p.normally_open,
        param_ms: p.bounce_ms,
        input_ms: 0.0,
        rng: 0,
        contact: false,
        events: VecDeque::new(),
    }))
}

impl PartModel for Button {
    fn inputs(&self) -> &'static [InputSpec] {
        INPUTS
    }
    fn timed_capable(&self) -> bool {
        true
    }
    fn timed_now(&self, _: &Inputs) -> bool {
        !self.events.is_empty()
    }
    fn timed_init(&mut self, id: &str) {
        self.rng = seed_of(id);
    }
    /// A press or release at cycle `t` becomes a seeded chatter of an odd number of contact
    /// toggles inside `bounce_ms`, ending on the new state (identical for the same id and history).
    fn on_input(&mut self, name: &str, value: f64, t: u64) {
        if name == "bounce_ms" {
            self.input_ms = value;
            return;
        }
        if name != "pressed" {
            return;
        }
        let ms = if self.input_ms > 0.0 {
            self.input_ms
        } else {
            self.param_ms
        };
        let target = value >= 0.5;
        let cur = if self.events.is_empty() {
            !target
        } else {
            self.contact
        };
        self.events.clear();
        self.contact = cur;
        let span = us_to_cycles(ms * 1000.0);
        if ms <= 0.0 || span < 8 {
            self.contact = target;
            return;
        }
        let n = if cur == target { 0 } else { 1 + 2 * (next_rand(&mut self.rng) % 3) as usize };
        let mut at: Vec<u64> = (0..n).map(|_| 1 + next_rand(&mut self.rng) % (span - 1)).collect();
        at.sort_unstable();
        let mut level = cur;
        for a in at {
            level = !level;
            self.events.push_back((t + a, level));
        }
    }
    fn next_event(&self) -> Option<u64> {
        self.events.front().map(|e| e.0)
    }
    fn fire(&mut self, t: u64) -> bool {
        let before = self.contact;
        while let Some(&(at, lvl)) = self.events.front() {
            if at > t {
                break;
            }
            self.contact = lvl;
            self.events.pop_front();
        }
        before != self.contact
    }
    fn merged_pins(&self) -> Vec<(usize, usize)> {
        vec![(self.a1, self.a2), (self.b1, self.b2)]
    }
    fn stamp(&self, nodes: &[usize], inp: &Inputs, o: &SolverOptions, out: &mut Vec<Element>) {
        let pressed = if self.events.is_empty() {
            inp.get("pressed").is_some_and(|v| *v >= 0.5)
        } else {
            self.contact
        };
        let closed = pressed == self.normally_open;
        out.push(Element::Resistor {
            a: nodes[self.a1],
            b: nodes[self.b1],
            ohm: if closed {
                o.button_closed_ohm
            } else {
                o.button_open_ohm
            },
        });
    }
}
