//! Potentiometer: wiper divider into an ADC pin, and PWM duty measurement on the pin bus.
use pinboard_core::board::Board;
use pinboard_core::circuit::component_loader::ComponentLibrary;
use pinboard_core::circuit::{
    BreadboardPreset, BreadboardSpec, Circuit, CircuitError, CircuitSpec, Hole, Node,
    PlacedComponent, Wire,
};
use pinboard_core::mcu::PinBus;

fn setup() -> (Board, ComponentLibrary, CircuitSpec) {
    let root = env!("CARGO_MANIFEST_DIR");
    let board = Board::load(format!("{root}/../boards/uno/board.toml")).unwrap();
    let lib = ComponentLibrary::scan(format!("{root}/../components")).unwrap();
    let h = |c, r| Node::Hole {
        breadboard: 0,
        hole: Hole::strip(c, r),
    };
    let wire = |a: &str, b| Wire {
        a: Node::BoardPin(a.into()),
        b,
    };
    // Pot at b10 (a), b11 (wiper), b12 (b): a to GND, b to 5V, wiper to A0.
    let spec = CircuitSpec {
        breadboards: vec![BreadboardSpec::new(0, BreadboardPreset::Full)],
        wires: vec![
            wire("GND", h('a', 10)),
            wire("A0", h('a', 11)),
            wire("5V", h('a', 12)),
        ],
        components: vec![PlacedComponent {
            id: "pot1".into(),
            component: "potentiometer".into(),
            holes: vec![
                (0, Hole::strip('b', 10)),
                (0, Hole::strip('b', 11)),
                (0, Hole::strip('b', 12)),
            ],
        }],
    };
    (board, lib, spec)
}

#[test]
fn wiper_drives_the_analog_pin_proportionally() {
    let (board, lib, spec) = setup();
    let mut c = Circuit::build(&board, &lib, &spec).unwrap();
    let mut pins = PinBus::new(70);
    for (pos, volts) in [(0.0, 0.0), (0.25, 1.25), (0.5, 2.5), (1.0, 5.0)] {
        c.set_position("pot1", pos).unwrap();
        c.update(&mut pins).unwrap();
        let v = f64::from(pins.read_analog(14)); // A0 = digital 14 on the Uno
        assert!((v - volts).abs() < 0.01, "pos {pos}: {v} V, want {volts}");
    }
}

#[test]
fn position_is_clamped_and_unknown_ids_rejected() {
    let (board, lib, spec) = setup();
    let mut c = Circuit::build(&board, &lib, &spec).unwrap();
    let mut pins = PinBus::new(70);
    c.set_position("pot1", 7.0).unwrap();
    c.update(&mut pins).unwrap();
    assert!(f64::from(pins.read_analog(14)) > 4.99);
    c.set_position("pot1", f64::NAN).unwrap(); // falls back to the middle
    c.update(&mut pins).unwrap();
    assert!((f64::from(pins.read_analog(14)) - 2.5).abs() < 0.01);
    assert!(matches!(
        c.set_position("nope", 0.5),
        Err(CircuitError::UnknownInstance(_))
    ));
}

#[test]
fn duty_window_measures_high_time_and_edges() {
    let mut p = PinBus::new(20);
    p.set_mcu(9, true, false, false);
    // 100 cycles per period: high 25, low 75, for 10 periods.
    for _ in 0..10 {
        p.set_override(9, Some(true));
        p.advance(25);
        p.set_override(9, Some(false));
        p.advance(75);
    }
    let (total, pins) = p.take_duty();
    assert_eq!(total, 1000);
    assert_eq!(pins[9].0, 250);
    assert!(pins[9].1 >= 20);
    assert_eq!(pins[3], (0, 0));
    // A pin held high shows full duty and no edges in the next window.
    p.set_override(9, Some(true));
    p.take_duty();
    p.advance(500);
    let (total, pins) = p.take_duty();
    assert_eq!((total, pins[9]), (500, (500, 0)));
}
