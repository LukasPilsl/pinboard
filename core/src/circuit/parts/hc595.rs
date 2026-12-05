//! 74HC595 8-bit serial-in, parallel-out shift register with output latch (DIP-16). K5 timed part.
//!
//! Pins: `q0`..`q7`, `q7s` (serial out), `ser`, `srclk`, `rclk`, `oe` (active low), `srclr`
//! (active low), `vcc`, `gnd`. SRCLK rising shifts `ser` in (first bit in ends on Q7 after eight
//! clocks, so `shiftOut(MSBFIRST)` of a byte gives Q_i = bit i). RCLK rising copies the shift
//! register to the output latch (a simultaneous SRCLK edge sees the old shift value, as on the
//! chip). SRCLR low clears the shift register at once (not the latch). OE high opens Q0..Q7 (Q7S
//! stays driven). Outputs are 25 ohm sources (0 V / VCC) present only while `vcc - gnd` is at
//! least 2 V; an unpowered chip loses its contents. Floating control inputs read low.
//! Outputs: `q0`..`q7` (what the pins drive, 0 while open), `q7s`.
use crate::circuit::component::Component;
use crate::circuit::part::{self, Inputs, Outputs, PartModel, PartType};
use crate::circuit::solver::{Element, SolverOptions, Supply};
use serde::Deserialize;

pub static PART: PartType = PartType {
    type_name: "hc595",
    parse,
};

const MIN_SUPPLY_V: f64 = 2.0;
const SUPPLY_LOAD_OHM: f64 = 1e6;

fn d_ohm() -> f64 {
    25.0
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Params {
    #[serde(default = "d_ohm")]
    output_ohm: f64,
}

const PINS: [&str; 16] = [
    "q0", "q1", "q2", "q3", "q4", "q5", "q6", "q7", "q7s", "ser", "srclk", "rclk", "oe", "srclr",
    "vcc", "gnd",
];

struct Hc595 {
    q: [usize; 8],
    q7s: usize,
    ser: usize,
    srclk: usize,
    rclk: usize,
    oe: usize,
    srclr: usize,
    vcc: usize,
    gnd: usize,
    ohm: f64,
    shift: u8,
    store: u8,
    powered: bool,
    l_srclk: bool,
    l_rclk: bool,
    l_oe: bool,
    l_srclr: bool,
}

fn parse(t: &toml::Table, c: &Component) -> Result<Box<dyn PartModel>, String> {
    let p: Params = part::params(t)?;
    for n in PINS {
        part::pin_index(c, n)?;
    }
    part::require_pin_count(c, "hc595", PINS.len())?;
    part::positive("output_ohm", p.output_ohm, 1e6)?;
    let ix = |n: &str| part::pin_index(c, n);
    Ok(Box::new(Hc595 {
        q: [
            ix("q0")?,
            ix("q1")?,
            ix("q2")?,
            ix("q3")?,
            ix("q4")?,
            ix("q5")?,
            ix("q6")?,
            ix("q7")?,
        ],
        q7s: ix("q7s")?,
        ser: ix("ser")?,
        srclk: ix("srclk")?,
        rclk: ix("rclk")?,
        oe: ix("oe")?,
        srclr: ix("srclr")?,
        vcc: ix("vcc")?,
        gnd: ix("gnd")?,
        ohm: p.output_ohm,
        shift: 0,
        store: 0,
        powered: false,
        l_srclk: false,
        l_rclk: false,
        l_oe: false,
        l_srclr: false,
    }))
}

impl Hc595 {
    fn open(&self) -> bool {
        self.l_oe
    }
}

impl PartModel for Hc595 {
    fn timed_capable(&self) -> bool {
        true
    }
    fn stamp(&self, nodes: &[usize], _: &Inputs, _: &SolverOptions, out: &mut Vec<Element>) {
        out.push(Element::Resistor {
            a: nodes[self.vcc],
            b: nodes[self.gnd],
            ohm: SUPPLY_LOAD_OHM,
        });
        let supply = Some(Supply {
            pos: nodes[self.vcc],
            neg: nodes[self.gnd],
            min_v: MIN_SUPPLY_V,
        });
        let mut src = |node: usize, high: bool| {
            // High is the part's own VCC rail behind the output resistance, low is GND.
            out.push(Element::Source {
                node,
                reference: if high { nodes[self.vcc] } else { nodes[self.gnd] },
                volts: 0.0,
                ohm: self.ohm,
                supply,
            });
        };
        if !self.open() {
            for (i, &q) in self.q.iter().enumerate() {
                src(nodes[q], self.store >> i & 1 == 1);
            }
        }
        src(nodes[self.q7s], self.shift >> 7 & 1 == 1);
    }
    fn observe(&mut self, v: &[Option<f64>], board_vcc: f64, _t: u64) -> bool {
        let vcc = part::supply_of(v, self.vcc, self.gnd, board_vcc);
        let g = v[self.gnd].unwrap_or(0.0);
        let lvl = |i: usize, prev: bool| part::schmitt(prev, v[i].map(|x| x - g), vcc);
        let powered = v[self.vcc].is_some_and(|x| x - g >= MIN_SUPPLY_V);
        let (srclk, rclk, oe, srclr) = (
            lvl(self.srclk, self.l_srclk),
            lvl(self.rclk, self.l_rclk),
            lvl(self.oe, self.l_oe),
            lvl(self.srclr, self.l_srclr),
        );
        let ser = lvl(self.ser, false);
        let before = (self.shift, self.store, self.l_oe, self.powered);
        if !powered {
            self.shift = 0;
            self.store = 0;
        } else {
            if !srclr {
                self.shift = 0;
            }
            if rclk && !self.l_rclk {
                self.store = self.shift;
            }
            if srclk && !self.l_srclk && srclr {
                self.shift = self.shift << 1 | u8::from(ser);
            }
        }
        self.powered = powered;
        self.l_srclk = srclk;
        self.l_rclk = rclk;
        self.l_oe = oe;
        self.l_srclr = srclr;
        before != (self.shift, self.store, self.l_oe, self.powered)
    }
    fn timed_outputs(&self, out: &mut Outputs) {
        for i in 0..8 {
            let on = self.powered && !self.open() && self.store >> i & 1 == 1;
            out.insert(format!("q{i}"), f64::from(u8::from(on)));
        }
        out.insert(
            "q7s".into(),
            f64::from(u8::from(self.powered && self.shift >> 7 & 1 == 1)),
        );
    }
}
