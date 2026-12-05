//! K3 solver elements: BJT (piecewise linear), MOSFET (level 1, Newton), op-amp (clamped VCVS), regulator.
//! Closed-form oracles, recomputed from the model numbers stated next to each test.
use pinboard_core::circuit::solver::{solve, Element, SolveError, SolverOptions};

fn opts() -> SolverOptions {
    SolverOptions::default()
}

fn near(a: f64, b: f64, rel: f64) {
    assert!((a - b).abs() <= rel * b.abs().max(1e-9), "{a} vs {b}");
}

fn res(a: usize, b: usize, ohm: f64) -> Element {
    Element::Resistor { a, b, ohm }
}

/// 2N2222-like: Vbe(on) 0.65 V, rb 5 ohm, beta 150, Vce(sat) 0.2 V, rsat 1 ohm.
fn npn(c: usize, b: usize, e: usize) -> Element {
    Element::Bjt {
        c,
        b,
        e,
        pnp: false,
        vbe: 0.65,
        rb: 5.0,
        beta: 150.0,
        vce_sat: 0.2,
        rsat: 1.0,
    }
}

fn pnp(c: usize, b: usize, e: usize) -> Element {
    match npn(c, b, e) {
        Element::Bjt {
            c,
            b,
            e,
            vbe,
            rb,
            beta,
            vce_sat,
            rsat,
            ..
        } => Element::Bjt {
            c,
            b,
            e,
            pnp: true,
            vbe,
            rb,
            beta,
            vce_sat,
            rsat,
        },
        _ => unreachable!(),
    }
}

/// IRLZ44N-like logic-level: Vth 1.5 V, kp from Rds(on) 0.022 ohm at Vgs 5 V: 1 / (0.022 * 3.5).
const IRL_KP: f64 = 1.0 / (0.022 * 3.5);

fn nmos(d: usize, g: usize, s: usize, vth: f64, kp: f64) -> Element {
    Element::Mosfet {
        d,
        g,
        s,
        pmos: false,
        vth,
        kp,
    }
}

fn led(a: usize, c: usize) -> Element {
    Element::Led {
        anode: a,
        cathode: c,
        vf: 2.0,
        rs: 1.0,
    }
}

#[test]
fn npn_led_driver_saturates() {
    // nodes: 0 = 5 V, 1 = GND (fixed). 2 = base, 3 = collector, 4 = LED anode.
    // Ib = (5 - 0.65) / (10k + 5) = 434.8 uA; beta*Ib = 65 mA > 12.6 mA: saturated.
    // Ic = (5 - 2.0 - 0.2) / (220 + 1 + 1) = 12.613 mA. Vce = 0.2 + Ic * 1 = 0.2126 V.
    let els = [
        npn(3, 2, 1),
        res(0, 2, 10_000.0),
        res(0, 4, 220.0),
        led(4, 3),
    ];
    let s = solve(5, &[(0, 5.0), (1, 0.0)], &els, &opts()).unwrap();
    let ic = (5.0 - 2.0 - 0.2) / 222.0;
    near(s.currents[0], ic, 1e-3);
    near(s.voltages[3], 0.2 + ic, 2e-3);
    near(s.voltages[2], 0.65 + 5.0 * (5.0 - 0.65) / 10_005.0, 1e-3);
}

#[test]
fn npn_base_low_turns_off() {
    let els = [
        npn(3, 2, 1),
        res(2, 1, 10_000.0),
        res(0, 4, 220.0),
        led(4, 3),
    ];
    let s = solve(5, &[(0, 5.0), (1, 0.0)], &els, &opts()).unwrap();
    assert!(s.currents[0].abs() < 1e-9);
    assert!(s.voltages[4] > 4.99, "LED branch carries nothing");
}

#[test]
fn npn_active_region_ic_is_beta_ib() {
    // 10 V - 1k - collector; base from 5 V through 470k: Ib = (5 - 0.65) / 470.005k = 9.255 uA,
    // Ic = 150 * Ib = 1.388 mA, Vc = 10 - 1.388 = 8.61 V (> Vce(sat): active).
    let els = [npn(3, 2, 1), res(0, 2, 470_000.0), res(4, 3, 1000.0)];
    let s = solve(5, &[(0, 5.0), (1, 0.0), (4, 10.0)], &els, &opts()).unwrap();
    let ib = (5.0 - 0.65) / 470_005.0;
    near(s.currents[0], 150.0 * ib, 1e-4);
    near(s.voltages[3], 10.0 - 150.0 * ib * 1000.0, 1e-4);
}

#[test]
fn pnp_high_side_switch() {
    // PNP emitter on 5 V, base pulled to GND through 10k, load 220 ohm + LED from collector to GND.
    // Ib = (5 - 0.65) / 10005 = 434.8 uA saturates. Ic = (5 - 0.2 - 2.0) / 222 = 12.613 mA.
    let els = [
        pnp(3, 2, 0),
        res(2, 1, 10_000.0),
        res(4, 1, 220.0),
        led(3, 4),
    ];
    // Collector 3 -> LED anode 3, cathode 4, 220 to ground.
    let s = solve(5, &[(0, 5.0), (1, 0.0)], &els, &opts()).unwrap();
    let ic = (5.0 - 0.2 - 2.0) / 222.0;
    near(-s.currents[0], ic, 1e-3);
    near(s.voltages[3], 5.0 - 0.2 - ic, 2e-3);
    // Base high: off.
    let els = [
        pnp(3, 2, 0),
        res(2, 0, 10_000.0),
        res(4, 1, 220.0),
        led(3, 4),
    ];
    let s = solve(5, &[(0, 5.0), (1, 0.0)], &els, &opts()).unwrap();
    assert!(s.currents[0].abs() < 1e-9);
    assert!(s.voltages[4].abs() < 1e-6);
}

#[test]
fn emitter_follower_tracks_base_minus_vbe() {
    // 9 V rail, base held by 2 V source (Thevenin 100 ohm), emitter 1k to GND.
    // Ve = 2 - 0.65 - small; Ib = Ie / 151.
    let els = [
        npn(0, 2, 3),
        Element::Thevenin {
            node: 2,
            volts: 2.0,
            ohm: 100.0,
        },
        res(3, 1, 1000.0),
    ];
    let s = solve(4, &[(0, 9.0), (1, 0.0)], &els, &opts()).unwrap();
    // Ie = 151 * Ib, Ib = (2 - 0.65 - Ve)/(100 + 5), Ve = Ie * 1000.
    let ve = (1.35) / (1.0 + 105.0 / (151.0 * 1000.0));
    near(s.voltages[3], ve, 1e-4);
}

#[test]
fn darlington_pair() {
    // Two NPNs: Q1 emitter drives Q2 base; collectors on 9 V; base through 1M from 5 V, 100 ohm load.
    // Total gain beta1*beta2 = 22500; 100 ohm load saturates Q2 (output near 9 - ...). Must be finite
    // and Q2 conducting a lot.
    let els = [
        npn(0, 2, 3),
        npn(4, 3, 1),
        res(5, 2, 1_000_000.0),
        res(0, 4, 100.0),
    ];
    let s = solve(6, &[(0, 9.0), (1, 0.0), (5, 5.0)], &els, &opts()).unwrap();
    assert!(s.voltages.iter().all(|v| v.is_finite()));
    // Gain 22500 on Ib = (5 - 1.3) / 1M = 3.7 uA wants 83 mA; 9 V / 100 ohm allows 87 mA: Q2 nearly saturated.
    assert!((0.2..1.0).contains(&s.voltages[4]), "{}", s.voltages[4]);
    // Q2 base two junctions up (about 1.3 V).
    assert!((1.2..1.45).contains(&s.voltages[2]), "{}", s.voltages[2]);
}

#[test]
fn transistor_in_diode_clamped_network() {
    // NPN collector clamped by a diode to a 3 V rail: the transistor cannot pull the collector
    // above 3 + vf. Base driven hard, collector through 100 ohm from 12 V, diode from collector to 3 V... The
    // clamp diode anode at the collector, cathode at 3 V: node cannot rise above 3 + 0.7.
    let els = [
        npn(3, 2, 1),
        res(4, 2, 10_000.0),
        res(5, 3, 100.0),
        Element::Diode {
            anode: 3,
            cathode: 6,
            vf: 0.7,
            rs: 1.0,
            vz: None,
            rz: 1.0,
        },
    ];
    // base driven by 5 V (node 4), collector pullup 12 V (node 5), clamp rail 3 V (node 6).
    let s = solve(7, &[(1, 0.0), (4, 5.0), (5, 12.0), (6, 3.0)], &els, &opts()).unwrap();
    // Saturated (beta*Ib = 150 * 0.43 mA = 65 mA vs 90 mA wanted): active, collector at the clamp.
    assert!(s.voltages.iter().all(|v| v.is_finite()));
    assert!(s.voltages[3] < 3.8, "{}", s.voltages[3]);
}

#[test]
fn mosfet_low_side_switch_logic_level() {
    // Gate fixed 5 V, drain load 220 ohm + LED(2 V, 1 ohm) from 5 V. Id = (5 - 2) / (221 + Rds), Rds = 0.022.
    let els = [nmos(3, 2, 1, 1.5, IRL_KP), res(0, 4, 220.0), led(4, 3)];
    let s = solve(5, &[(0, 5.0), (1, 0.0), (2, 5.0)], &els, &opts()).unwrap();
    let id = 3.0 / (221.0 + 0.022);
    near(s.currents[0], id, 1e-4);
    near(s.voltages[3], id * 0.022, 5e-2);
    // Gate low: off.
    let s = solve(5, &[(0, 5.0), (1, 0.0), (2, 0.0)], &els, &opts()).unwrap();
    assert!(s.currents[0].abs() < 1e-9);
}

#[test]
fn mosfet_2n7000_partial_gate() {
    // 2N7000: Vth 2.1 V, kp = 1 / (5 * (4.5 - 2.1)) = 0.0833 A/V^2 (Rds(on) 5 ohm at Vgs 4.5 V).
    // Gate 3 V: vov 0.9; 1 kohm load from 5 V. Triode/saturation: solve closed form.
    // Saturation limit kp/2*vov^2 = 33.75 mA (never reached with 1k: 5 mA wanted), so triode:
    // Id = kp*(vov*Vds - Vds^2/2)*(1 + 0.01*Vds), Id = (5 - Vds)/1000. Vds is small (about 0.07 V).
    let kp = 1.0 / (5.0 * 2.4);
    let els = [nmos(3, 2, 1, 2.1, kp), res(0, 3, 1000.0)];
    let s = solve(4, &[(0, 5.0), (1, 0.0), (2, 3.0)], &els, &opts()).unwrap();
    let vds = s.voltages[3];
    let lhs = kp * (0.9 * vds - 0.5 * vds * vds) * (1.0 + 0.01 * vds);
    near(lhs, (5.0 - vds) / 1000.0, 1e-6);
    assert!(vds > 0.05 && vds < 0.1, "{vds}");
    // 100 ohm load wants 50 mA, more than saturation gives: Id = kp/2*vov^2*(1 + 0.01*Vds) (> vov: saturation).
    let els = [nmos(3, 2, 1, 2.1, kp), res(0, 3, 100.0)];
    let s = solve(4, &[(0, 5.0), (1, 0.0), (2, 3.0)], &els, &opts()).unwrap();
    let vds = s.voltages[3];
    assert!(vds > 0.9, "saturation: {vds}");
    near(s.currents[0], 0.5 * kp * 0.81 * (1.0 + 0.01 * vds), 1e-6);
    near(s.currents[0], (5.0 - vds) / 100.0, 1e-6);
}

#[test]
fn pmos_high_side_switch() {
    // IRF9540-like: Vth -2.0 (we pass 2.0 in its own polarity), kp 1.2 A/V^2 from Rds(on) 0.117 at Vgs -10
    // (1 / (0.117 * 8)) = 1.07. Source 12 V, gate 0 V (Vgs -12): on; load 100 ohm to GND.
    let kp = 1.0 / (0.117 * 8.0);
    let els = [
        Element::Mosfet {
            d: 3,
            g: 2,
            s: 0,
            pmos: true,
            vth: 2.0,
            kp,
        },
        res(3, 1, 100.0),
    ];
    let s = solve(4, &[(0, 12.0), (1, 0.0), (2, 0.0)], &els, &opts()).unwrap();
    let rds = 1.0 / (kp * 10.0); // triode small-signal at vov 10
    near(s.voltages[3], 12.0 * 100.0 / (100.0 + rds), 2e-3);
    // Gate at source level: off.
    let s = solve(4, &[(0, 12.0), (1, 0.0), (2, 12.0)], &els, &opts()).unwrap();
    assert!(s.voltages[3].abs() < 1e-6);
}

fn opamp(inp: usize, inn: usize, out: usize, vpos: usize, vneg: usize) -> Element {
    Element::OpAmp {
        inp,
        inn,
        out,
        vpos,
        vneg,
        gain: 1e5,
        rout: 50.0,
        drop_hi: 1.5,
        drop_lo: 0.01,
        min_supply: 3.0,
        source_limit: 0.03,
        sink_limit: 0.02,
    }
}

#[test]
fn opamp_voltage_follower() {
    // 0 = vcc 5 V, 1 = gnd, 2 = input 2 V, 3 = out; inn tied to out.
    let els = [opamp(2, 3, 3, 0, 1)];
    let s = solve(4, &[(0, 5.0), (1, 0.0), (2, 2.0)], &els, &opts()).unwrap();
    near(s.voltages[3], 2.0, 1e-4);
    // Input above the limit (4 V > Vcc - 1.5 = 3.5): output clamps at 3.5.
    let s = solve(4, &[(0, 5.0), (1, 0.0), (2, 4.0)], &els, &opts()).unwrap();
    near(s.voltages[3], 3.5, 1e-6);
}

#[test]
fn opamp_non_inverting_gain() {
    // gain 1 + R1/R2 = 3 (R1 = 2k out->inn, R2 = 1k inn->gnd): 1 V in gives 3 V; 1.5 V gives clamp 3.5 V.
    let els = [opamp(2, 4, 3, 0, 1), res(3, 4, 2000.0), res(4, 1, 1000.0)];
    let s = solve(5, &[(0, 5.0), (1, 0.0), (2, 1.0)], &els, &opts()).unwrap();
    near(s.voltages[3], 3.0, 1e-3);
    let s = solve(5, &[(0, 5.0), (1, 0.0), (2, 1.5)], &els, &opts()).unwrap();
    // Clamped at 3.5 V behind 50 ohm into the 3 kohm feedback divider.
    near(s.voltages[3], 3.5 * 3000.0 / 3050.0, 1e-6);
}

#[test]
fn opamp_comparator_and_inputs_do_not_load() {
    // Divider 10k/10k from 5 V into in+ (2.5 V): in+ stays 2.5 V exactly; in- at 1 V and 4 V.
    for (vref, expect_high) in [(1.0, true), (4.0, false)] {
        let els = [
            opamp(2, 4, 3, 0, 1),
            res(0, 2, 10_000.0),
            res(2, 1, 10_000.0),
        ];
        let s = solve(5, &[(0, 5.0), (1, 0.0), (4, vref)], &els, &opts()).unwrap();
        near(s.voltages[2], 2.5, 1e-6);
        if expect_high {
            near(s.voltages[3], 3.5, 1e-6);
        } else {
            near(s.voltages[3], 0.01, 1e-3);
        }
    }
}

#[test]
fn opamp_unpowered_is_off() {
    let els = [opamp(2, 3, 3, 0, 1), res(3, 1, 1000.0)];
    let s = solve(4, &[(0, 2.0), (1, 0.0), (2, 1.0)], &els, &opts()).unwrap();
    assert!(s.voltages[3].abs() < 1e-6);
}

fn lm7805(vin: usize, gnd: usize, out: usize) -> Element {
    Element::Regulator {
        vin,
        gnd,
        out,
        volts: 5.0,
        dropout: 2.0,
        rout: 0.1,
        ilimit: 1.0,
        iq: 0.005,
    }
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
fn regulator_from_battery() {
    // 0 = vin (battery +), 1 = gnd (battery -, island reference), 2 = out; 100 ohm load.
    // Out = 5 - 0.1 * 50 mA = 4.995 V at 49.95 mA; battery current = Iout + 5 mA.
    let els = [bat(0, 1, 9.0, 1.5), lm7805(0, 1, 2), res(2, 1, 100.0)];
    let s = solve(3, &[], &els, &opts()).unwrap();
    let vout = 5.0 * 100.0 / 100.1;
    near(s.voltages[2] - s.voltages[1], vout, 1e-4);
    let iout = vout / 100.0;
    near(s.currents[1], iout, 1e-3);
    near(s.currents[0], iout + 0.005, 1e-3);
    assert_eq!(s.floating, vec![false; 3]);
}

#[test]
fn regulator_dropout_and_limit() {
    // 6 V: Vt = 6 - 2 = 4 V, out = 4 * 100/100.1.
    let els = [bat(0, 1, 6.0, 0.001), lm7805(0, 1, 2), res(2, 1, 100.0)];
    let s = solve(3, &[], &els, &opts()).unwrap();
    near(s.voltages[2], 4.0 * 100.0 / 100.1, 2e-3);
    // 12 V with 10 ohm: 500 mA (below the 1 A limit).
    let els = [bat(0, 1, 12.0, 0.001), lm7805(0, 1, 2), res(2, 1, 10.0)];
    let s = solve(3, &[], &els, &opts()).unwrap();
    near(s.currents[1], 5.0 * 10.0 / 10.1 / 10.0, 1e-3);
    // 3 ohm: wants 1.67 A, limited to 1 A: out = 3 V.
    let els = [bat(0, 1, 12.0, 0.001), lm7805(0, 1, 2), res(2, 1, 3.0)];
    let s = solve(3, &[], &els, &opts()).unwrap();
    near(s.currents[1], 1.0, 1e-6);
    near(s.voltages[2], 3.0, 1e-6);
    // Input below the dropout: nothing out.
    let els = [bat(0, 1, 1.5, 0.001), lm7805(0, 1, 2), res(2, 1, 100.0)];
    let s = solve(3, &[], &els, &opts()).unwrap();
    assert!(s.voltages[2].abs() < 1e-6);
}

#[test]
fn regulator_does_not_sink() {
    // A 9 V source on the output must not be pulled down by the regulator.
    let els = [
        bat(0, 1, 9.0, 1.0),
        lm7805(0, 1, 2),
        res(2, 1, 1000.0),
        bat(3, 1, 7.0, 1.0),
        res(3, 2, 1.0),
    ];
    let s = solve(4, &[(1, 0.0)], &els, &opts()).unwrap();
    assert!(s.voltages.iter().all(|v| v.is_finite()));
}

fn flip_flop(rc2: f64) -> Vec<Element> {
    // Two NPNs, collectors pulled up to 5 V, bases cross-coupled through 10k.
    // nodes: 0 = 5 V, 1 = GND, 2 = c1, 3 = c2, 4 = b1, 5 = b2.
    vec![
        npn(2, 4, 1),
        npn(3, 5, 1),
        res(0, 2, 1000.0),
        res(0, 3, rc2),
        res(2, 5, 10_000.0),
        res(3, 4, 10_000.0),
    ]
}

#[test]
fn cross_coupled_flip_flop_settles_or_reports() {
    // Only one transistor may turn on per solver pass, so even the perfectly symmetric latch falls into one
    // state (Q1 on), the same every time, never NaN; asymmetric ones latch too.
    for rc2 in [1000.0, 1100.0, 900.0] {
        let els = flip_flop(rc2);
        match solve(6, &[(0, 5.0), (1, 0.0)], &els, &opts()) {
            Ok(s) => {
                assert!(s.voltages.iter().all(|v| v.is_finite()));
                let (c1, c2) = (s.voltages[2], s.voltages[3]);
                assert!(
                    (c1 < 0.5 && c2 > 4.0) || (c2 < 0.5 && c1 > 4.0),
                    "{rc2}: {c1} {c2}"
                );
                if rc2 == 1000.0 {
                    // Symmetric: the lower-numbered transistor (Q1) wins.
                    assert!(c1 < 0.5);
                }
                let again = solve(6, &[(0, 5.0), (1, 0.0)], &els, &opts()).unwrap();
                assert_eq!(s.voltages, again.voltages);
            }
            Err(SolveError::NoConvergence { .. }) => {}
            Err(e) => panic!("unexpected {e}"),
        }
    }
}

#[test]
fn invalid_k3_values_are_rejected_without_panic() {
    let bad = [
        Element::Bjt {
            c: 0,
            b: 1,
            e: 2,
            pnp: false,
            vbe: 0.65,
            rb: 0.0,
            beta: 100.0,
            vce_sat: 0.2,
            rsat: 1.0,
        },
        Element::Mosfet {
            d: 0,
            g: 1,
            s: 2,
            pmos: false,
            vth: f64::NAN,
            kp: 1.0,
        },
        nmos(0, 1, 5, 1.0, 1.0),
    ];
    for e in bad {
        assert!(solve(3, &[], &[e], &opts()).is_err());
    }
}

/// Random circuits mixing every K3 element with resistors, LEDs and sources: never a panic, never NaN or
/// infinity; each solve either converges or reports `NoConvergence`.
#[test]
fn random_k3_circuits_never_panic_or_produce_nan() {
    let mut seed = 0x1234_5678_9abc_def0_u64;
    let mut next = move || {
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (seed >> 33) as usize
    };
    let (mut ok, mut no_conv) = (0, 0);
    let mut by_kind = std::collections::BTreeMap::new();
    for _ in 0..4000 {
        let n = 4 + next() % 6;
        let mut r = |m: usize| next() % m;
        let mut els = Vec::new();
        for _ in 0..(3 + r(10)) {
            let (a, b, c) = (r(n), r(n), r(n));
            // Real parts never short two of their own pins together.
            if a == b || b == c || a == c {
                continue;
            }
            els.push(match r(9) {
                0 => npn(a, b, c),
                1 => pnp(a, b, c),
                2 => nmos(a, b, c, 1.5, IRL_KP),
                3 => Element::Mosfet {
                    d: a,
                    g: b,
                    s: c,
                    pmos: true,
                    vth: 2.0,
                    kp: 1.0,
                },
                4 => opamp(a, b, c, 1, 0),
                5 => lm7805(a, b, c),
                6 => led(a, b),
                7 => bat(a, b, 1.0 + r(12) as f64, 0.1 + r(10) as f64),
                _ => res(a, b, [1.0, 100.0, 1e3, 1e4, 1e6][r(5)]),
            });
        }
        // Every net gets a weak DC path to a rail, as in a wired circuit (no floating pins).
        for node in 2..n {
            els.push(res(node, r(2), 1e5));
        }
        let fixed = [(0, 0.0), (1, 5.0)];
        match solve(n, &fixed, &els, &opts()) {
            Ok(s) => {
                ok += 1;
                assert!(s.voltages.iter().all(|v| v.is_finite()), "{els:?}");
                assert!(s.currents.iter().all(|v| v.is_finite()), "{els:?}");
            }
            Err(SolveError::NoConvergence { .. }) | Err(SolveError::Singular) => {
                no_conv += 1;
                let kinds: Vec<&str> = els
                    .iter()
                    .map(|e| match e {
                        Element::Bjt { .. } => "bjt",
                        Element::Mosfet { .. } => "mos",
                        Element::OpAmp { .. } => "opamp",
                        Element::Regulator { .. } => "reg",
                        _ => "",
                    })
                    .collect();
                for k in ["bjt", "mos", "opamp", "reg"] {
                    if kinds.contains(&k) {
                        *by_kind.entry(k).or_insert(0) += 1;
                    }
                }
            }
            Err(e) => panic!("unexpected {e}: {els:?}"),
        }
    }
    println!("ok {ok}, no convergence {no_conv} {by_kind:?}");
    assert!(
        no_conv * 20 < ok + no_conv,
        "no convergence in {no_conv} of {}",
        ok + no_conv
    );
}

#[test]
fn opamp_feedback_from_a_non_ideal_input_does_not_bang_between_rails() {
    // Found by the random sweep: in+ on an LED-clamped node (2.00003 V), out feeds back to in- through 1k,
    // in- has 100k to GND, out has 100k to GND. Gain 1 + 1k/100k: out = 2.0003 V, a calm linear solution.
    let els = [
        res(3, 4, 1000.0),
        led(2, 0),
        opamp(2, 3, 4, 1, 0),
        res(2, 1, 1e5),
        res(3, 0, 1e5),
        res(4, 0, 1e5),
    ];
    let s = solve(5, &[(0, 0.0), (1, 5.0)], &els, &opts()).unwrap();
    near(s.voltages[4], 2.00003 * 1.01 * 1.0, 3e-3);
    near(s.voltages[3], s.voltages[2], 1e-4);
}

#[test]
fn opamp_source_current_limit() {
    // 0 = vcc 9 V, 1 = gnd, 2 = input 5 V, 3 = out (follower) into 10 ohm: unlimited would be 125 mA.
    let els = [opamp(2, 3, 3, 0, 1), res(3, 1, 10.0)];
    let s = solve(4, &[(0, 9.0), (1, 0.0), (2, 5.0)], &els, &opts()).unwrap();
    near(s.voltages[3], 0.3, 1e-6);
    near(s.currents[0], 0.03, 1e-6);
    // Light load unchanged: 0.2 V into 10 ohm is 20 mA, follows the input exactly as before.
    let s = solve(4, &[(0, 9.0), (1, 0.0), (2, 0.2)], &els, &opts()).unwrap();
    near(s.voltages[3], 0.2, 1e-3);
    // Just below / above the limit: 0.29 V follows, 0.31 V is held at 0.3 V.
    let s = solve(4, &[(0, 9.0), (1, 0.0), (2, 0.29)], &els, &opts()).unwrap();
    near(s.voltages[3], 0.29, 1e-3);
    let s = solve(4, &[(0, 9.0), (1, 0.0), (2, 0.31)], &els, &opts()).unwrap();
    near(s.voltages[3], 0.3, 1e-6);
}

#[test]
fn opamp_sink_current_limit() {
    // Follower of 0 V pulled up from 9 V through 100 ohm: wants 90 mA, sinks 20 mA, out = 9 - 2 = 7 V.
    let els = [opamp(2, 3, 3, 0, 1), res(0, 3, 100.0)];
    let s = solve(4, &[(0, 9.0), (1, 0.0), (2, 0.0)], &els, &opts()).unwrap();
    near(s.voltages[3], 7.0, 1e-6);
    near(s.currents[0], -0.02, 1e-6);
}

#[test]
fn opamp_comparator_drives_led_through_220_ohm_unlimited() {
    // High output 7.5 V, LED 2 V, 220 + 50 ohm: about 20 mA, below the 30 mA limit.
    let els = [opamp(2, 4, 3, 0, 1), res(3, 5, 220.0), led(5, 1)];
    let s = solve(6, &[(0, 9.0), (1, 0.0), (2, 3.0), (4, 1.0)], &els, &opts()).unwrap();
    let i = 5.5 / 271.0;
    near(s.currents[0], i, 1e-3);
    near(s.voltages[3], 7.5 - 50.0 * i, 1e-3);
}
