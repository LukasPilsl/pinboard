//! K3 regression guard: 1000 random circuits made only of pre-K3 elements (resistor, LED, diode, zener,
//! switch, gated source, battery, Thevenin, unstable) must solve to exactly the same f64 bits as before K3.
//! The golden hash was produced with the pre-K3 solver (`main` at commit 06fe7fd) on the same generator.
use pinboard_core::circuit::solver::{solve, Element, SolverOptions, Supply, SwitchControl};

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.0 >> 11
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
    fn f(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * (self.next() % 1_000_003) as f64 / 1_000_003.0
    }
    fn ohm(&mut self) -> f64 {
        [0.01, 1.0, 10.0, 220.0, 1e3, 4.7e3, 1e5, 1e7][self.below(8)] * self.f(0.9, 1.1)
    }
}

fn circuit(r: &mut Rng) -> (usize, Vec<(usize, f64)>, Vec<Element>) {
    let n = 3 + r.below(6);
    let mut fixed = vec![(0, 0.0)];
    if r.below(2) == 0 {
        fixed.push((1, [3.3, 5.0, 9.0][r.below(3)]));
    }
    let count = 2 + r.below(11);
    let mut els = Vec::new();
    for _ in 0..count {
        let (a, b, c, d) = (r.below(n), r.below(n), r.below(n), r.below(n));
        els.push(match r.below(9) {
            0 | 1 => Element::Resistor { a, b, ohm: r.ohm() },
            2 => Element::Led {
                anode: a,
                cathode: b,
                vf: r.f(1.6, 3.2),
                rs: r.f(0.5, 30.0),
            },
            3 => Element::Diode {
                anode: a,
                cathode: b,
                vf: r.f(0.2, 0.8),
                rs: r.f(0.5, 30.0),
                vz: (r.below(2) == 0).then(|| r.f(2.0, 12.0)),
                rz: r.f(0.5, 30.0),
            },
            4 => Element::Switch {
                a,
                b,
                on_ohm: 0.01,
                off_ohm: 1e12,
                control: if r.below(2) == 0 {
                    SwitchControl::Closed(r.below(2) == 0)
                } else {
                    SwitchControl::Voltage {
                        pos: c,
                        neg: d,
                        close_above: r.f(1.0, 3.0),
                        open_below: r.f(0.0, 1.0),
                    }
                },
            },
            5 => Element::Source {
                node: a,
                reference: b,
                volts: r.f(0.0, 5.0),
                ohm: r.f(1.0, 1000.0),
                supply: (r.below(2) == 0).then(|| Supply {
                    pos: c,
                    neg: d,
                    min_v: r.f(1.0, 4.0),
                }),
            },
            6 => Element::Battery {
                pos: a,
                neg: b,
                volts: r.f(1.0, 12.0),
                ohm: r.f(0.1, 20.0),
            },
            7 => Element::Thevenin {
                node: a,
                volts: r.f(0.0, 5.0),
                ohm: r.f(1.0, 1000.0),
            },
            _ => {
                if r.below(25) == 0 {
                    Element::Unstable { a, b }
                } else {
                    Element::Resistor { a, b, ohm: r.ohm() }
                }
            }
        });
    }
    (n, fixed, els)
}

fn fnv(h: &mut u64, x: u64) {
    *h ^= x;
    *h = h.wrapping_mul(0x100000001b3);
}

/// Hash of every result bit of 1000 random circuits.
fn sweep() -> u64 {
    let mut r = Rng(0x9E3779B97F4A7C15);
    let mut h = 0xcbf29ce484222325u64;
    let (mut ok, mut err) = (0, 0);
    for _ in 0..1000 {
        let (n, fixed, els) = circuit(&mut r);
        match solve(n, &fixed, &els, &SolverOptions::default()) {
            Ok(s) => {
                ok += 1;
                fnv(&mut h, 1);
                for v in s.voltages.iter().chain(&s.currents) {
                    fnv(&mut h, v.to_bits());
                }
                for f in &s.floating {
                    fnv(&mut h, u64::from(*f));
                }
                fnv(&mut h, s.iterations as u64);
            }
            Err(e) => {
                err += 1;
                fnv(&mut h, 2);
                for b in format!("{e:?}").bytes() {
                    fnv(&mut h, u64::from(b));
                }
            }
        }
    }
    println!("ok {ok} err {err}");
    h
}

#[test]
fn pre_k3_circuits_are_bit_identical() {
    let h = sweep();
    println!("sweep hash {h:#018x}");
    assert_eq!(h, GOLDEN);
}

const GOLDEN: u64 = 0x8b6898bfd505a5aa;
