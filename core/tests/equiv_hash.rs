//! Golden equivalence test: 500 pseudo-random old-style circuits (every part on a breadboard). One
//! FNV hash covers the exact f64 bits of every solved voltage and current (and every error text) and
//! must equal `GOLDEN`. Any solved value that moves, even by 1 ulp, fails this test.
//!
//! The generator draws only from the fixed `kinds` list below, not from the whole component library,
//! so adding new parts does not change these circuits or the hash. Update `GOLDEN` only for an
//! intentional change to the solver or to these eight parts' models. To print the new value, run
//! `cargo test -p pinboard-core --test equiv_hash -- --nocapture` and read the `TOTAL` line.
use pinboard_core::board::Board;
use pinboard_core::circuit::component_loader::ComponentLibrary;
use pinboard_core::circuit::{
    BreadboardPreset, BreadboardSpec, Circuit, CircuitSpec, Hole, Node, PlacedComponent, Wire,
};
use pinboard_core::mcu::PinBus;

struct Lcg(u64);
impl Lcg {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.0 >> 33
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}
fn fnv(h: &mut u64, v: u64) {
    for b in v.to_le_bytes() {
        *h ^= u64::from(b);
        *h = h.wrapping_mul(0x100000001b3);
    }
}

const GOLDEN: u64 = 0xc2e2_3178_8f98_ba8f;

#[test]
fn old_style_circuits_hash() {
    let root = env!("CARGO_MANIFEST_DIR");
    let lib = ComponentLibrary::scan(format!("{root}/../components")).unwrap();
    let board = Board::load(format!("{root}/../boards/uno/board.toml")).unwrap();
    let kinds: [(&str, usize); 8] = [
        ("resistor", 2),
        ("led", 2),
        ("battery-9v", 2),
        ("power-supply", 2),
        ("diode", 2),
        ("pushbutton", 4),
        ("battery-2xaa", 2),
        ("ldr", 2),
    ];
    let pins = ["GND", "5V", "D13", "D7", "A0", "3V3"];
    let mut rng = Lcg(12345);
    let mut total = 0xcbf29ce484222325u64;
    for n in 0..500 {
        let np = 1 + rng.below(5) as usize;
        let mut components = Vec::new();
        for i in 0..np {
            let (c, legs) = kinds[rng.below(kinds.len() as u64) as usize];
            let rows: Vec<u32> = (0..legs).map(|_| 1 + rng.below(8) as u32).collect();
            components.push(PlacedComponent {
                id: format!("p{i}"),
                component: c.into(),
                holes: rows
                    .iter()
                    .enumerate()
                    .map(|(k, r)| {
                        (
                            0,
                            Hole::strip(
                                (b'a' + (i * 2 + k % 2) as u8) as char,
                                *r + (k as u32 / 2) * 10,
                            ),
                        )
                    })
                    .collect(),
            });
        }
        let mut wires = Vec::new();
        for _ in 0..rng.below(5) {
            let hole = |r: &mut Lcg| Node::Hole {
                breadboard: 0,
                hole: Hole::strip((b'a' + r.below(10) as u8) as char, 1 + r.below(18) as u32),
            };
            let a = if rng.below(2) == 0 {
                Node::BoardPin(pins[rng.below(pins.len() as u64) as usize].into())
            } else {
                hole(&mut rng)
            };
            wires.push(Wire {
                a,
                b: hole(&mut rng),
            });
        }
        let spec = CircuitSpec {
            breadboards: vec![BreadboardSpec::new(0, BreadboardPreset::Full)],
            wires,
            components,
        };
        let mut h = 0xcbf29ce484222325u64;
        match Circuit::build(&board, &lib, &spec) {
            Err(e) => {
                for b in e.to_string().bytes() {
                    fnv(&mut h, u64::from(b));
                }
            }
            Ok(mut c) => {
                let mut bus = PinBus::new(70);
                match c.update(&mut bus) {
                    Err(e) => {
                        for b in format!("{e:?}").bytes() {
                            fnv(&mut h, u64::from(b));
                        }
                    }
                    Ok(_) => {
                        let st = c.state().unwrap();
                        for v in &st.net_voltages {
                            fnv(&mut h, v.map_or(u64::MAX, f64::to_bits));
                        }
                        let mut ids: Vec<_> = st.component_ma.iter().collect();
                        ids.sort_by(|a, b| a.0.cmp(b.0));
                        for (k, v) in ids {
                            for b in k.bytes() {
                                fnv(&mut h, u64::from(b));
                            }
                            fnv(&mut h, v.to_bits());
                        }
                    }
                }
            }
        }
        fnv(&mut total, h);
        println!("circuit {n} {h:016x}");
    }
    println!("TOTAL {total:016x}");
    assert_eq!(
        total, GOLDEN,
        "solved values changed; if intended, set GOLDEN to {total:#018x}"
    );
}
