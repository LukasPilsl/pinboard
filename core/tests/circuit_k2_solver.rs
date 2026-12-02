//! K2 solver element: floating `Battery` (Norton stamp between any two nodes), island reference,
//! overload detection. Closed-form oracles.
use pinboard_core::circuit::solver::{
    battery_overloaded, solve, Element, SolveError, SolverOptions,
};

fn opts() -> SolverOptions {
    SolverOptions::default()
}

fn near(a: f64, b: f64, rel: f64) {
    assert!((a - b).abs() <= rel * b.abs().max(1e-12), "{a} vs {b}");
}

fn res(a: usize, b: usize, ohm: f64) -> Element {
    Element::Resistor { a, b, ohm }
}

fn bat(pos: usize, neg: usize, volts: f64, ohm: f64) -> Element {
    Element::Battery {
        pos,
        neg,
        volts,
        ohm,
    }
}

#[test]
fn island_battery_load_current_and_reference() {
    // nodes 0 (+), 1 (-); 9 V / 1.5 ohm into 1 kohm; no rail anywhere.
    let els = [bat(0, 1, 9.0, 1.5), res(0, 1, 1000.0)];
    let s = solve(2, &[], &els, &opts()).unwrap();
    near(s.currents[1], 9.0 / 1001.5, 1e-9);
    near(s.currents[0], 9.0 / 1001.5, 1e-9);
    assert!(s.voltages[1].abs() < 1e-12, "minus is the island reference");
    near(s.voltages[0], 9.0 * 1000.0 / 1001.5, 1e-9);
    assert_eq!(s.floating, vec![false, false]);
    assert!(!battery_overloaded(&els[0], s.currents[0]));
}

#[test]
fn grounded_minus_and_raised_minus() {
    // minus on a rail at 0 V, then on a rail at 3 V (battery rides on top of it).
    for base in [0.0, 3.0] {
        let s = solve(
            3,
            &[(1, base)],
            &[bat(0, 1, 9.0, 1.5), res(0, 2, 1000.0), res(2, 1, 500.0)],
            &opts(),
        )
        .unwrap();
        let i = 9.0 / 1501.5;
        near(s.currents[0], i, 1e-6);
        near(s.voltages[2], base + i * 500.0, 1e-6);
    }
}

#[test]
fn series_parallel_and_fixed_conflict() {
    // Series: 1.5 V/0.15 + 3 V/0.3 across 100 ohm.
    let s = solve(
        3,
        &[],
        &[bat(1, 0, 1.5, 0.15), bat(2, 1, 3.0, 0.3), res(2, 0, 100.0)],
        &opts(),
    )
    .unwrap();
    near(s.currents[2], 4.5 / 100.45, 1e-9);
    // Battery with both terminals on fixed rails: finite, current (9 - 5)/1.5, flagged.
    let els = [bat(0, 1, 9.0, 1.5)];
    let s = solve(2, &[(0, 5.0), (1, 0.0)], &els, &opts()).unwrap();
    near(s.currents[0], 4.0 / 1.5, 1e-9);
    assert!(battery_overloaded(&els[0], s.currents[0]));
}

#[test]
fn lone_battery_does_not_go_singular_or_nan() {
    let s = solve(2, &[], &[bat(0, 1, 9.0, 1.5)], &opts()).unwrap();
    assert!(s.voltages.iter().all(|x| x.is_finite()));
    near(s.voltages[0] - s.voltages[1], 9.0, 1e-9);
    // Two unrelated islands: a battery pair and a resistor pair; only the resistor island floats.
    let s = solve(4, &[], &[bat(0, 1, 3.0, 0.3), res(2, 3, 1e3)], &opts()).unwrap();
    assert_eq!(s.floating, vec![false, false, true, true]);
    // Battery shorted onto itself (pos == neg): finite, flagged.
    let els = [bat(0, 0, 3.0, 0.3)];
    let s = solve(1, &[], &els, &opts()).unwrap();
    assert!(s.voltages[0].is_finite());
    assert!(battery_overloaded(&els[0], s.currents[0]));
}

#[test]
fn bad_battery_values_are_rejected() {
    for e in [
        bat(0, 1, f64::NAN, 1.0),
        bat(0, 1, 9.0, 0.0),
        bat(0, 1, 9.0, -1.0),
        bat(0, 1, 9.0, f64::INFINITY),
        bat(0, 7, 9.0, 1.0),
    ] {
        assert!(
            matches!(
                solve(2, &[], &[e], &opts()),
                Err(SolveError::InvalidValue(_))
            ),
            "expected InvalidValue"
        );
    }
}
