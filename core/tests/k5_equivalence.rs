//! K5 equivalence guard: random circuits of the pre-K5 parts (and the unchanged pushbutton),
//! solved with random MCU pin states. An FNV hash over the exact f64 bits of every net voltage,
//! component current and part output must equal `GOLDEN` (recorded on `main` before K5), so any
//! change to the stamps or solves of old parts, even by 1e-7, fails the test. The timed loop
//! must stay out of the old path entirely.
//!
//! Wider sweep against another checkout (prints the hash, no assert):
//! `PB_EQUIV_N=500 cargo test -p pinboard-core --test k5_equivalence -- --nocapture`.
//! If a deliberate change to an old part moves the hash, re-record `GOLDEN` from the printed value.
use pinboard_core::board::Board;
use pinboard_core::circuit::component_loader::ComponentLibrary;
use pinboard_core::circuit::{
    BreadboardPreset, BreadboardSpec, Circuit, CircuitSpec, Hole, Node, PlacedComponent, Wire,
};
use pinboard_core::mcu::PinBus;

const OLD: &[&str] = &[
    "resistor",
    "led",
    "diode",
    "diode-zener",
    "diode-schottky",
    "potentiometer",
    "pushbutton",
    "switch-slide",
    "switch-toggle",
    "tmp36",
    "ldr",
    "ntc-10k",
    "battery-9v",
    "power-supply",
    "dc-motor",
    "rgb-led",
    "buzzer-active",
    "joystick",
    "led-bar",
    "seven-segment",
];

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

/// Circuits in the default (asserted) run.
const DEFAULT_N: usize = 200;
/// Hash of the default run, recorded on `main` (pre-K5).
const GOLDEN: u64 = 0x5ebb_8dd0_b535_7ceb;

#[test]
fn equivalence_hash() {
    let custom: Option<usize> = std::env::var("PB_EQUIV_N")
        .ok()
        .and_then(|v| v.parse().ok());
    let n_circuits = custom.unwrap_or(DEFAULT_N);
    let root = env!("CARGO_MANIFEST_DIR");
    let board = Board::load(format!("{root}/../boards/uno/board.toml")).unwrap();
    let lib = ComponentLibrary::scan(format!("{root}/../components")).unwrap();
    let mut rng = Rng(12345);
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut feed = |x: u64| {
        for b in x.to_le_bytes() {
            hash ^= u64::from(b);
            hash = hash.wrapping_mul(0x0100_0000_01b3);
        }
    };
    let mut built = 0;
    for _ in 0..n_circuits {
        let n = 1 + rng.below(4);
        let mut comps = Vec::new();
        let mut row = 1u32;
        for i in 0..n {
            let name = OLD[rng.below(OLD.len() as u64) as usize];
            let Some(def) = lib.get(name) else { continue };
            let holes = (0..def.pins.len())
                .map(|_| {
                    row += 1 + rng.below(2) as u32;
                    (0usize, Hole::strip('a', row.min(60)))
                })
                .collect();
            comps.push(PlacedComponent {
                id: format!("c{i}"),
                component: name.into(),
                holes,
            });
        }
        let mut wires = Vec::new();
        let pins = ["D2", "D3", "D4", "D5", "5V", "GND", "A0", "D13"];
        for _ in 0..(2 + rng.below(5)) {
            let r = 1 + rng.below(row.min(60) as u64) as u32;
            let bp = pins[rng.below(pins.len() as u64) as usize];
            wires.push(Wire {
                a: Node::BoardPin(bp.into()),
                b: Node::Hole {
                    breadboard: 0,
                    hole: Hole::strip('b', r),
                },
            });
        }
        let spec = CircuitSpec {
            breadboards: vec![BreadboardSpec::new(0, BreadboardPreset::Full)],
            wires,
            components: comps,
        };
        let Ok(mut c) = Circuit::build(&board, &lib, &spec) else {
            feed(0xdead);
            continue;
        };
        built += 1;
        for k in 0..3 {
            let mut bus = PinBus::new(70);
            for p in [2u8, 3, 4, 5, 13, 14] {
                let m = rng.below(4);
                bus.set_mcu(p, m != 0, m & 1 == 1, m == 0 && rng.below(2) == 1);
            }
            if k == 1 {
                for cm in &spec.components {
                    let _ = c.set_input(&cm.id, "pressed", 1.0);
                    let _ = c.set_input(&cm.id, "position", 0.3);
                }
            }
            match c.solve(&bus) {
                Ok(st) => {
                    for v in &st.net_voltages {
                        feed(v.map_or(1, f64::to_bits));
                    }
                    let mut ma: Vec<_> = st.component_ma.iter().collect();
                    ma.sort_by(|a, b| a.0.cmp(b.0));
                    for (id, v) in ma {
                        feed(id.len() as u64);
                        feed(v.to_bits());
                    }
                    let mut o: Vec<_> = st.part_outputs.iter().collect();
                    o.sort_by(|a, b| a.0.cmp(b.0));
                    for (id, m) in o {
                        feed(id.len() as u64);
                        for (name, v) in m {
                            feed(name.len() as u64);
                            feed(v.to_bits());
                        }
                    }
                }
                Err(_) => feed(0xbeef),
            }
        }
    }
    println!("EQUIV n={n_circuits} built={built} hash={hash:016x}");
    if custom.is_none() {
        assert!(built > DEFAULT_N / 2, "too few circuits built: {built}");
        assert_eq!(hash, GOLDEN, "old-part results changed: hash {hash:#018x}");
    }
}
