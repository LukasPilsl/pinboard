//! K1 solver elements: generalized diode (forward, off, zener breakdown), controlled switch,
//! referenced and gated source. Oracles are the closed-form circuits of docs/component-catalog.md
//! section 5; the diode is also compared against the analytic Shockley solution.
use pinboard_core::circuit::solver::{
    solve, Element, SolveError, SolverOptions, Supply, SwitchControl,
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

fn diode(anode: usize, cathode: usize, vf: f64, rs: f64) -> Element {
    Element::Diode {
        anode,
        cathode,
        vf,
        rs,
        vz: None,
        rz: 1.0,
    }
}

fn zener(anode: usize, cathode: usize, vz: f64) -> Element {
    Element::Diode {
        anode,
        cathode,
        vf: 0.7,
        rs: 1.0,
        vz: Some(vz),
        rz: 1.0,
    }
}

// node 0 = rail, 1 = mid, 2 = GND in the small circuits below.

#[test]
fn silicon_diode_oracle_13_ma_and_reversed_blocks() {
    let fwd = [res(0, 1, 330.0), diode(1, 2, 0.7, 1.0)];
    let s = solve(3, &[(0, 5.0), (2, 0.0)], &fwd, &opts()).unwrap();
    near(s.currents[1] * 1e3, 13.0, 0.01);
    let rev = [res(0, 1, 330.0), diode(2, 1, 0.7, 1.0)];
    let s = solve(3, &[(0, 5.0), (2, 0.0)], &rev, &opts()).unwrap();
    assert!(s.currents[1].abs() < 1e-9, "{}", s.currents[1]);
    near(s.voltages[1], 5.0, 1e-6);
}

#[test]
fn schottky_oracle_14_2_ma() {
    let els = [res(0, 1, 330.0), diode(1, 2, 0.3, 1.0)];
    let s = solve(3, &[(0, 5.0), (2, 0.0)], &els, &opts()).unwrap();
    near(s.currents[1] * 1e3, 14.2, 0.01);
}

#[test]
fn zener_5v1_from_12v_clamps() {
    // 12 V - 1k - zener (reverse: anode at GND) - GND.
    let els = [res(0, 1, 1000.0), zener(2, 1, 5.1)];
    let s = solve(3, &[(0, 12.0), (2, 0.0)], &els, &opts()).unwrap();
    near(s.voltages[1], 5.1, 0.005);
    near(s.currents[0] * 1e3, 6.9, 0.01);
    // Zener current flows cathode to anode: negative in the anode->cathode convention.
    near(s.currents[1] * 1e3, -6.9, 0.01);
}

#[test]
fn zener_below_breakdown_blocks_and_forward_conducts() {
    // 3 V across 5.1 V zener, reverse: no current, node follows the rail.
    let els = [res(0, 1, 1000.0), zener(2, 1, 5.1)];
    let s = solve(3, &[(0, 3.0), (2, 0.0)], &els, &opts()).unwrap();
    near(s.voltages[1], 3.0, 1e-6);
    // Forward: acts like a 0.7 V diode.
    let els = [res(0, 1, 1000.0), zener(1, 2, 5.1)];
    let s = solve(3, &[(0, 5.0), (2, 0.0)], &els, &opts()).unwrap();
    near(s.currents[1] * 1e3, 4.3 / 1001.0 * 1e3, 0.01);
}

#[test]
fn diode_chain_conducts_or_blocks() {
    // 5 diodes in series from 12 V through 100 ohm: nodes 0 rail, 1..=5 chain, 6 GND.
    let mut els = vec![res(0, 1, 100.0)];
    for i in 1..5 {
        els.push(diode(i, i + 1, 0.7, 1.0));
    }
    els.push(diode(5, 6, 0.7, 1.0));
    let s = solve(7, &[(0, 12.0), (6, 0.0)], &els, &opts()).unwrap();
    near(s.currents[1] * 1e3, (12.0 - 3.5) / 105.0 * 1e3, 0.01);
    assert!(s.iterations <= 50);
    // 20 diodes need 14 V: off at 12 V.
    let mut els = vec![res(0, 1, 100.0)];
    for i in 1..=20 {
        els.push(diode(i, i + 1, 0.7, 1.0));
    }
    let s = solve(22, &[(0, 12.0), (21, 0.0)], &els, &opts()).unwrap();
    assert!(s.currents[1].abs() < 1e-9);
    // Reverse chain from the other side blocks as well.
    let mut els = vec![res(0, 1, 100.0)];
    for i in 1..5 {
        els.push(diode(i + 1, i, 0.7, 1.0));
    }
    els.push(diode(6, 5, 0.7, 1.0));
    let s = solve(7, &[(0, 12.0), (6, 0.0)], &els, &opts()).unwrap();
    assert!(s.currents[1].abs() < 1e-9);
}

#[test]
fn zener_in_series_with_resistor_from_5v_converges_quickly() {
    // 5 V - 220 - 3.3 V zener (reverse) - GND.
    let els = [res(0, 1, 220.0), zener(2, 1, 3.3)];
    let s = solve(3, &[(0, 5.0), (2, 0.0)], &els, &opts()).unwrap();
    near(s.voltages[1], 3.3, 0.005);
    near(s.currents[0] * 1e3, 1.7 / 220.0 * 1e3, 0.01);
    assert!(s.iterations < 10, "{}", s.iterations);
}

fn shockley_current(vs: f64, r: f64) -> f64 {
    // 1N4148: Is = 2.52 nA, n = 1.752, Vt = 25.85 mV. Solve vs = vd + r*Id(vd) by bisection.
    let (is, nvt) = (2.52e-9, 1.752 * 0.02585);
    let id = |v: f64| is * ((v / nvt).exp() - 1.0);
    let (mut lo, mut hi) = (0.0, vs);
    for _ in 0..200 {
        let mid = 0.5 * (lo + hi);
        if mid + r * id(mid) > vs {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    id(0.5 * (lo + hi))
}

#[test]
fn piecewise_diode_matches_shockley_within_tolerance() {
    // Catalog 1N4148 fit: vf 0.62 V, rs 8 ohm. Currents from 1 mA to ~30 mA, 10 percent.
    let mut checked = 0;
    for vs in [3.3, 5.0, 9.0, 12.0] {
        for r in [330.0, 470.0, 1000.0, 2200.0, 4700.0, 10_000.0] {
            let want = shockley_current(vs, r);
            if want < 1e-3 {
                continue;
            }
            let els = [res(0, 1, r), diode(1, 2, 0.62, 8.0)];
            let s = solve(3, &[(0, vs), (2, 0.0)], &els, &opts()).unwrap();
            let got = s.currents[1];
            assert!(
                (got - want).abs() <= 0.10 * want,
                "vs {vs} r {r}: pwl {got} vs shockley {want}"
            );
            checked += 1;
        }
    }
    assert!(checked >= 10, "{checked}");
}

#[test]
fn forward_drop_at_5ma_is_about_0_66_v() {
    // Source sized for 5 mA: (vs - 0.66)/r = 5 mA. The catalog diode fit: 0.62 + 5 mA * 8 ohm.
    let els = [res(0, 1, 868.0), diode(1, 2, 0.62, 8.0)];
    let s = solve(3, &[(0, 5.0), (2, 0.0)], &els, &opts()).unwrap();
    near(s.currents[1] * 1e3, 5.0, 0.01);
    near(s.voltages[1], 0.66, 0.01);
}

#[test]
fn pathological_circuits_error_without_panic_or_nan() {
    // Non-convergence: unstable element alongside diodes.
    let els = [
        res(0, 1, 100.0),
        diode(1, 2, 0.7, 1.0),
        Element::Unstable { a: 1, b: 2 },
    ];
    let r = solve(3, &[(0, 5.0), (2, 0.0)], &els, &opts());
    assert_eq!(r, Err(SolveError::NoConvergence { iterations: 50 }));
    // Anti-parallel pair across a rail: converges, finite.
    let els = [
        res(0, 1, 10.0),
        diode(1, 2, 0.7, 1e-3),
        diode(2, 1, 0.7, 1e-3),
    ];
    let s = solve(3, &[(0, 5.0), (2, 0.0)], &els, &opts()).unwrap();
    assert!(s.voltages.iter().chain(&s.currents).all(|x| x.is_finite()));
    // Invalid values are rejected, not propagated.
    for bad in [
        diode(1, 2, f64::NAN, 1.0),
        diode(1, 2, 0.7, 0.0),
        diode(1, 2, 0.7, f64::INFINITY),
        Element::Diode {
            anode: 1,
            cathode: 2,
            vf: 0.7,
            rs: 1.0,
            vz: Some(-5.0),
            rz: 1.0,
        },
        Element::Diode {
            anode: 1,
            cathode: 2,
            vf: 0.7,
            rs: 1.0,
            vz: Some(f64::NAN),
            rz: 1.0,
        },
        Element::Switch {
            a: 1,
            b: 2,
            on_ohm: -1.0,
            off_ohm: 1e9,
            control: SwitchControl::Closed(true),
        },
        Element::Source {
            node: 1,
            reference: 2,
            volts: f64::NAN,
            ohm: 50.0,
            supply: None,
        },
        diode(1, 9, 0.7, 1.0),
    ] {
        assert!(
            matches!(
                solve(3, &[(0, 5.0), (2, 0.0)], &[res(0, 1, 100.0), bad], &opts()),
                Err(SolveError::InvalidValue(_))
            ),
            "expected InvalidValue"
        );
    }
    // Extreme but valid values stay finite or return a clean error.
    let els = [res(0, 1, 1e-9), diode(1, 2, 0.7, 1e-9), zener(2, 1, 1.0)];
    if let Ok(s) = solve(3, &[(0, 1e6), (2, 0.0)], &els, &opts()) {
        assert!(s.voltages.iter().all(|x| x.is_finite()));
    }
}

#[test]
fn iteration_cap_is_respected() {
    let mut o = opts();
    o.max_iterations = 2;
    // 8 diodes need more than 2 state passes to settle against the cap.
    let mut els = vec![res(0, 1, 100.0)];
    for i in 1..8 {
        els.push(diode(i, i + 1, 0.7, 1.0));
    }
    els.push(Element::Unstable { a: 1, b: 8 });
    let r = solve(9, &[(0, 12.0), (8, 0.0)], &els, &o);
    assert_eq!(r, Err(SolveError::NoConvergence { iterations: 2 }));
}

fn switch(a: usize, b: usize, control: SwitchControl) -> Element {
    Element::Switch {
        a,
        b,
        on_ohm: 0.01,
        off_ohm: 1e12,
        control,
    }
}

#[test]
fn switch_open_and_closed_divider() {
    // 5 V - 10k - mid - switch - 10k - GND; nodes 0 rail, 1 mid, 2 lower, 3 GND.
    for (closed, want) in [(true, 2.5), (false, 5.0)] {
        let els = [
            res(0, 1, 10e3),
            switch(1, 2, SwitchControl::Closed(closed)),
            res(2, 3, 10e3),
        ];
        let s = solve(4, &[(0, 5.0), (3, 0.0)], &els, &opts()).unwrap();
        near(s.voltages[1], want, 0.001);
    }
}

#[test]
fn open_switch_is_not_a_connection() {
    // Only an open switch ties node 1 to the rail: node 1 reports floating.
    let els = [switch(0, 1, SwitchControl::Closed(false))];
    let s = solve(2, &[(0, 5.0)], &els, &opts()).unwrap();
    assert!(s.floating[1]);
    let els = [switch(0, 1, SwitchControl::Closed(true))];
    let s = solve(2, &[(0, 5.0)], &els, &opts()).unwrap();
    assert!(!s.floating[1]);
    near(s.voltages[1], 5.0, 1e-6);
}

#[test]
fn voltage_controlled_switch_has_hysteresis_band() {
    // Control node 1 is a fixed divider; load LED-style: 5 V - 1k - sw - GND.
    // nodes: 0 rail 5 V, 1 control, 2 load mid, 3 GND.
    let run = |ctl: f64| {
        let els = [
            Element::Thevenin {
                node: 1,
                volts: ctl,
                ohm: 10.0,
            },
            res(0, 2, 1000.0),
            switch(
                2,
                3,
                SwitchControl::Voltage {
                    pos: 1,
                    neg: 3,
                    close_above: 3.0,
                    open_below: 2.0,
                },
            ),
        ];
        solve(4, &[(0, 5.0), (3, 0.0)], &els, &opts()).unwrap()
    };
    assert!(run(4.0).voltages[2] < 0.1); // above close threshold: closed
    near(run(1.0).voltages[2], 5.0, 1e-3); // below open threshold: open
    near(run(2.5).voltages[2], 5.0, 1e-3); // inside band starts open
}

#[test]
fn referenced_source_follows_reference_and_gates_on_supply() {
    // nodes: 0 vcc rail, 1 out, 2 gnd rail. Source 0.75 V, 50 ohm, needs 2.7 V.
    let src = |supply: Option<Supply>| Element::Source {
        node: 1,
        reference: 2,
        volts: 0.75,
        ohm: 50.0,
        supply,
    };
    let sup = Some(Supply {
        pos: 0,
        neg: 2,
        min_v: 2.7,
    });
    let s = solve(3, &[(0, 5.0), (2, 0.0)], &[src(sup)], &opts()).unwrap();
    near(s.voltages[1], 0.75, 1e-6);
    assert!(!s.floating[1]);
    // Underpowered: out is high impedance and floats.
    let s = solve(3, &[(0, 2.0), (2, 0.0)], &[src(sup)], &opts()).unwrap();
    assert!(s.floating[1]);
    assert_eq!(s.currents[0], 0.0);
    // Reference at a raised "ground" shifts the output; load current droops it.
    let els = [src(None), res(1, 3, 50.0)];
    let s = solve(4, &[(2, 1.0), (3, 0.0)], &els, &opts()).unwrap();
    near(s.voltages[1], (1.0 + 0.75) * 50.0 / 100.0 + 0.0, 1e-6);
    near(s.currents[0], s.voltages[1] / 50.0, 1e-6);
}
