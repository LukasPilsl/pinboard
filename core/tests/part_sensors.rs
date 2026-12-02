//! Resistive sensors and pots through the full circuit stack on an Uno: `ldr`, `ntc-10k`,
//! `trimmer`, `slide-pot`. Known answers from docs/component-catalog.md section 5 (NTC) and from
//! the GL5528 model (LDR numbers recomputed here, see `ldr_divider_known_values`).
use pinboard_core::board::Board;
use pinboard_core::circuit::component_loader::ComponentLibrary;
use pinboard_core::circuit::{
    BreadboardPreset, BreadboardSpec, Circuit, CircuitSpec, Hole, Node, PlacedComponent, Wire,
};
use pinboard_core::mcu::PinBus;

fn hole(row: u32) -> Node {
    Node::Hole {
        breadboard: 0,
        hole: Hole::strip('a', row),
    }
}

/// 5 V -> row 1, fixed 10 kOhm between rows 1 and 2, sensor between rows 2 and 3, row 3 to GND,
/// A0 reads row 2. (`ground_side` true: the sensor is the lower leg of the divider.)
fn divider(sensor: &str) -> Circuit {
    let root = env!("CARGO_MANIFEST_DIR");
    let board = Board::load(format!("{root}/../boards/uno/board.toml")).unwrap();
    let mut lib = ComponentLibrary::scan(format!("{root}/../components")).unwrap();
    let mut r = lib.get("resistor").unwrap().clone();
    r.behavior.set_f64("resistance_ohm", 10_000.0);
    r.component.name = "r10k".into();
    lib.insert(r);
    let w = |pin: &str, row| Wire {
        a: Node::BoardPin(pin.into()),
        b: hole(row),
    };
    let spec = CircuitSpec {
        breadboards: vec![BreadboardSpec::new(0, BreadboardPreset::Full)],
        wires: vec![w("5V", 1), w("A0", 2), w("GND", 3)],
        components: vec![
            PlacedComponent {
                id: "r1".into(),
                component: "r10k".into(),
                holes: vec![(0, Hole::strip('b', 1)), (0, Hole::strip('b', 2))],
            },
            PlacedComponent {
                id: "s1".into(),
                component: sensor.into(),
                holes: vec![(0, Hole::strip('c', 2)), (0, Hole::strip('c', 3))],
            },
        ],
    };
    Circuit::build(&board, &lib, &spec).unwrap()
}

/// Trimmer or slide pot: a to GND, wiper to A0, b to 5 V.
fn pot(component: &str) -> Circuit {
    let root = env!("CARGO_MANIFEST_DIR");
    let board = Board::load(format!("{root}/../boards/uno/board.toml")).unwrap();
    let lib = ComponentLibrary::scan(format!("{root}/../components")).unwrap();
    let w = |pin: &str, row| Wire {
        a: Node::BoardPin(pin.into()),
        b: hole(row),
    };
    let spec = CircuitSpec {
        breadboards: vec![BreadboardSpec::new(0, BreadboardPreset::Full)],
        wires: vec![w("GND", 1), w("A0", 2), w("5V", 3)],
        components: vec![PlacedComponent {
            id: "p1".into(),
            component: component.into(),
            holes: (1..=3).map(|r| (0, Hole::strip('b', r))).collect(),
        }],
    };
    Circuit::build(&board, &lib, &spec).unwrap()
}

fn a0(c: &mut Circuit) -> f64 {
    let mut pins = PinBus::new(70);
    c.update(&mut pins).unwrap();
    f64::from(pins.read_analog(14))
}

fn adc(v: f64) -> i32 {
    (v / 5.0 * 1023.0).round() as i32
}

fn close(a: f64, want: f64, tol: f64) {
    assert!((a - want).abs() <= tol, "{a} vs {want} (+-{tol})");
}

#[test]
fn ldr_divider_known_values() {
    // 5 V - 10k - node - LDR - GND. GL5528 model: R = 10k * (10/lux)^0.7, lux = 10^(-2 + 6 s).
    let mut c = divider("ldr");
    // Default s = 0.5 = 10 lux: R = 10k, node 2.500 V, analogRead 512.
    let v = a0(&mut c);
    close(v, 2.5, 5e-3);
    assert!((adc(v) - 512).abs() <= 1, "{}", adc(v)); // 511.5 ideal
                                                      // s = 2/3 = 100 lux: R = 1995.26 ohm, node = 5 R/(10k + R) = 0.8316 V, analogRead 170.
    c.set_input("s1", "light", 2.0 / 3.0).unwrap();
    let v = a0(&mut c);
    close(v, 0.8316, 5e-3);
    assert_eq!(adc(v), 170);
    // Dark (s = 0): R = 1 MOhm, node = 5 * 1M / 1.01M = 4.9505 V, analogRead 1013.
    c.set_input("s1", "light", 0.0).unwrap();
    let v = a0(&mut c);
    close(v, 4.9505, 5e-3);
    assert_eq!(adc(v), 1013);
    // Brightest (s = 1): R clamps to 100 ohm, node = 5 * 100 / 10100 = 0.0495 V, analogRead 10.
    c.set_input("s1", "light", 1.0).unwrap();
    let v = a0(&mut c);
    close(v, 0.0495, 5e-3);
    assert_eq!(adc(v), 10);
}

#[test]
fn ldr_voltage_falls_monotonically_with_light() {
    let mut c = divider("ldr");
    let mut prev = f64::INFINITY;
    for i in 0..=10 {
        c.set_input("s1", "light", f64::from(i) / 10.0).unwrap();
        let v = a0(&mut c);
        assert!(v < prev, "step {i}: {v} !< {prev}");
        prev = v;
    }
}

#[test]
fn ntc_divider_catalog_oracle() {
    // 5 V - 10k - node - NTC - GND at 25, 0, 50 degC: R = 10k, 33.62k, 3.59k;
    // node 2.50, 3.85, 1.32 V (catalog section 5, +-2 percent).
    let mut c = divider("ntc-10k");
    let s = |t: f64| (t + 20.0) / 140.0;
    close(a0(&mut c), 2.5, 0.05); // default is 25 degC
    for (t, volts) in [(25.0, 2.5), (0.0, 3.85), (50.0, 1.32)] {
        c.set_input("s1", "temperature", s(t)).unwrap();
        let v = a0(&mut c);
        close(v, volts, 0.02 * volts);
    }
    // Exact beta-equation value at 0 degC: R = 33.623k, node = 5 R / (10k + R) = 3.8540 V.
    c.set_input("s1", "temperature", s(0.0)).unwrap();
    close(a0(&mut c), 3.854, 2e-3);
    // Colder reads higher voltage than hotter, over the whole range.
    c.set_input("s1", "temperature", 0.0).unwrap();
    let cold = a0(&mut c);
    c.set_input("s1", "temperature", 1.0).unwrap();
    let hot = a0(&mut c);
    assert!(cold > 4.0 && hot < 0.3, "{cold} {hot}");
}

#[test]
fn trimmer_and_slide_pot_quarter_position() {
    // Pot at 0.25 across 5 V: wiper 1.25 V, analogRead 256 (catalog section 5).
    for comp in ["trimmer", "slide-pot"] {
        let mut c = pot(comp);
        close(a0(&mut c), 2.5, 5e-3); // default: middle
        c.set_input("p1", "position", 0.25).unwrap();
        let v = a0(&mut c);
        close(v, 1.25, 5e-3);
        assert_eq!(adc(v), 256, "{comp}");
        c.set_input("p1", "position", 1.0).unwrap();
        close(a0(&mut c), 5.0, 5e-3);
        c.set_input("p1", "position", -3.0).unwrap(); // clamped
        close(a0(&mut c), 0.0, 5e-3);
        assert!(c.set_input("p1", "light", 1.0).is_err());
    }
}

#[test]
fn sensor_inputs_are_sanitised() {
    let mut c = divider("ldr");
    c.set_input("s1", "light", f64::NAN).unwrap();
    let v = a0(&mut c);
    assert!(v.is_finite() && (0.0..=5.0).contains(&v), "{v}");
    assert!(c.set_input("s1", "temperature", 0.5).is_err());
    let mut c = divider("ntc-10k");
    c.set_input("s1", "temperature", f64::NAN).unwrap();
    let v = a0(&mut c);
    assert!(v.is_finite() && (0.0..=5.0).contains(&v), "{v}");
    c.set_input("s1", "temperature", 99.0).unwrap();
    assert!(a0(&mut c) < 0.3);
}
