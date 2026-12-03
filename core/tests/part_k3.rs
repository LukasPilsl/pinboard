//! K3 active parts through the full circuit stack on an Uno: BJTs, MOSFETs, LM358, LM7805. Known
//! answers are recomputed from the TOML numbers (npn-2n2222: Vbe 0.65 V, rb 5 ohm, beta 150, Vce(sat) 0.2 V,
//! rsat 1 ohm; pnp-2n3906: beta 120; IRLZ44N: Vth 1.5 V, Rds(on) 0.022 ohm at 5 V; 2N7000: Vth 2.1 V,
//! 5 ohm at 4.5 V; IRF9540: Vth 3 V, 0.117 ohm at 10 V; LM358: gain 1e5, 50 ohm, Vcc - 1.5 V, 0.02 V;
//! LM7805: 5 V, 2 V dropout, 0.1 ohm, 1 A, 5 mA).
use pinboard_core::board::Board;
use pinboard_core::circuit::component_loader::ComponentLibrary;
use pinboard_core::circuit::{
    BreadboardPreset, BreadboardSpec, Circuit, CircuitSpec, CircuitState, Hole, Node,
    PlacedComponent, Wire,
};
use pinboard_core::mcu::PinBus;

fn board_lib() -> (Board, ComponentLibrary) {
    let root = env!("CARGO_MANIFEST_DIR");
    let mut lib = ComponentLibrary::scan(format!("{root}/../components")).unwrap();
    for (name, ohm) in [
        ("r100", 100.0),
        ("r220", 220.0),
        ("r1k", 1000.0),
        ("r2k", 2000.0),
        ("r3", 3.0),
        ("r4k", 4000.0),
        ("r10", 10.0),
        ("r10k", 10_000.0),
        ("r470k", 470_000.0),
    ] {
        let mut r = lib.get("resistor").unwrap().clone();
        r.component.name = name.into();
        r.behavior.set_f64("resistance_ohm", ohm);
        lib.insert(r);
    }
    let mut led = lib.get("led").unwrap().clone();
    led.component.name = "led2v".into();
    led.behavior.set_f64("forward_voltage_v", 2.0);
    lib.insert(led);
    for (name, volts) in [("cell1v", 1.0), ("cell2v5", 2.5), ("cell4v", 4.0)] {
        let mut cell = lib.get("battery-2xaa").unwrap().clone();
        cell.component.name = name.into();
        cell.behavior.set_f64("voltage_v", volts);
        cell.behavior.set_f64("internal_resistance_ohm", 0.1);
        lib.insert(cell);
    }
    let mut b12 = lib.get("battery-9v").unwrap().clone();
    b12.component.name = "battery-12v".into();
    b12.behavior.set_f64("voltage_v", 12.0);
    b12.behavior.set_f64("internal_resistance_ohm", 0.5);
    lib.insert(b12);
    (
        Board::load(format!("{root}/../boards/uno/board.toml")).unwrap(),
        lib,
    )
}

fn node(s: &str) -> Node {
    match s.strip_prefix('r').and_then(|n| n.parse::<u32>().ok()) {
        Some(row) => Node::Hole {
            breadboard: 0,
            hole: Hole::strip('a', row),
        },
        None => Node::BoardPin(s.into()),
    }
}

/// Part i sits in column `b`+i, one row number per pin (rows are nets). Wires join board pins
/// (`"5V"`, `"GND"`, `"D8"`) or rows (`"r3"`).
fn build(parts: &[(&str, &str, &[u32])], wires: &[(&str, &str)]) -> Circuit {
    let (board, lib) = board_lib();
    let spec = CircuitSpec {
        breadboards: vec![BreadboardSpec::new(0, BreadboardPreset::Full)],
        wires: wires
            .iter()
            .map(|(a, b)| Wire {
                a: node(a),
                b: node(b),
            })
            .collect(),
        components: parts
            .iter()
            .enumerate()
            .map(|(i, (id, comp, rows))| PlacedComponent {
                id: (*id).into(),
                component: (*comp).into(),
                holes: rows
                    .iter()
                    .map(|r| (0, Hole::strip((b'b' + i as u8) as char, *r)))
                    .collect(),
            })
            .collect(),
    };
    Circuit::build(&board, &lib, &spec).unwrap()
}

fn solve(c: &mut Circuit) -> CircuitState {
    solve_d8(c, None)
}

/// Solve with Arduino D8 as an output at `level` (None: left alone).
fn solve_d8(c: &mut Circuit, level: Option<bool>) -> CircuitState {
    let mut pins = PinBus::new(70);
    if let Some(l) = level {
        pins.set_mcu(8, true, l, false);
    }
    c.update(&mut pins).unwrap();
    c.state().unwrap().clone()
}

fn v(c: &Circuit, st: &CircuitState, row: u32) -> f64 {
    c.voltage(st, &node(&format!("r{row}"))).unwrap()
}

fn near(a: f64, b: f64, rel: f64) {
    assert!((a - b).abs() <= rel * b.abs().max(1e-9), "{a} vs {b}");
}

/// Level-1 drain current with the model's 0.01 /V channel-length modulation.
fn mos_id(kp: f64, vov: f64, vds: f64) -> f64 {
    let base = if vds < vov {
        kp * (vov * vds - 0.5 * vds * vds)
    } else {
        0.5 * kp * vov * vov
    };
    base * (1.0 + 0.01 * vds)
}

/// Drain voltage of a MOSFET with load `r` from `vs` (bisection on the load line).
fn drain_v(kp: f64, vov: f64, vs: f64, r: f64) -> f64 {
    let (mut lo, mut hi) = (0.0, vs);
    for _ in 0..200 {
        let mid = 0.5 * (lo + hi);
        if mos_id(kp, vov, mid) > (vs - mid) / r {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    0.5 * (lo + hi)
}

// ---------------------------------------------------------------- BJT

/// 5 V - 10k - base; 5 V - 220 - LED(2 V) - collector; emitter GND. Rows: 1 = 5 V, 2 = GND,
/// 3 = base, 4 = collector, 5 = LED anode.
fn npn_driver(q: &str, base_ohm: &str, pins: [u32; 3]) -> Circuit {
    build(
        &[
            ("q1", q, &pins),
            ("rb", base_ohm, &[1, 3]),
            ("rc", "r220", &[1, 5]),
            ("d1", "led2v", &[5, 4]),
        ],
        &[("5V", "r1"), ("GND", "r2")],
    )
}

#[test]
fn npn_2n2222_led_driver_saturates() {
    // Ib = (5 - 0.65) / 10005 = 435 uA, beta*Ib = 65 mA >> 12.6 mA: saturated.
    // Ic = (5 - 2.0 - 0.2) / (220 + 1 LED + 1 rsat) = 12.613 mA; Vce = 0.2 + Ic * 1 ohm.
    let mut c = npn_driver("npn-2n2222", "r10k", [2, 3, 4]);
    let st = solve(&mut c);
    let ic = 2.8 / 222.0;
    near(st.component_ma["q1"], ic * 1e3, 5e-3);
    near(st.component_ma["d1"], ic * 1e3, 5e-3);
    near(v(&c, &st, 4), 0.2 + ic, 5e-3);
    near(st.part_outputs["q1"]["ic_ma"], ic * 1e3, 5e-3);
    near(st.part_outputs["q1"]["vce"], 0.2 + ic, 5e-3);
    assert!(st.led_brightness["d1"] > 0.5);
}

#[test]
fn npn_bc547_has_collector_base_emitter_order() {
    // Same circuit with the BC547 footprint order C B E: rows listed per pin (collector, base, emitter).
    let mut c = npn_driver("npn-bc547", "r10k", [4, 3, 2]);
    let st = solve(&mut c);
    near(st.component_ma["q1"], 2.8 / 222.0 * 1e3, 5e-3);
}

#[test]
fn npn_base_low_is_off() {
    // Base row tied to GND through the base resistor: no collector current, LED dark.
    let mut c = build(
        &[
            ("q1", "npn-2n2222", &[2, 3, 4]),
            ("rb", "r10k", &[2, 3]),
            ("rc", "r220", &[1, 5]),
            ("d1", "led2v", &[5, 4]),
        ],
        &[("5V", "r1"), ("GND", "r2")],
    );
    let st = solve(&mut c);
    assert!(st.component_ma["q1"].abs() < 1e-6);
    assert!(st.component_ma["d1"].abs() < 1e-6);
    assert!(st.led_brightness["d1"] < 1e-6);
}

#[test]
fn npn_active_region_collector_current_is_beta_times_base_current() {
    // Base 470k from 5 V: Ib = 4.35 / 470005 = 9.2552 uA, Ic = 150 * Ib = 1.3883 mA through 1 kohm from 5 V.
    // Vc = 5 - 1.3883 = 3.6117 V (well above Vce(sat): active, not saturated).
    let mut c = build(
        &[
            ("q1", "npn-2n2222", &[2, 3, 4]),
            ("rb", "r470k", &[1, 3]),
            ("rc", "r1k", &[1, 4]),
        ],
        &[("5V", "r1"), ("GND", "r2")],
    );
    let st = solve(&mut c);
    let ib = 4.35 / 470_005.0;
    near(st.component_ma["q1"], 150.0 * ib * 1e3, 1e-4);
    near(v(&c, &st, 4), 5.0 - 150.0 * ib * 1000.0, 1e-4);
    // A BC547 (beta 200) in the same rig gets 200 / 150 of that.
    let mut c = build(
        &[
            ("q1", "npn-bc547", &[4, 3, 2]),
            ("rb", "r470k", &[1, 3]),
            ("rc", "r1k", &[1, 4]),
        ],
        &[("5V", "r1"), ("GND", "r2")],
    );
    let st = solve(&mut c);
    near(st.component_ma["q1"], 200.0 * ib * 1e3, 1e-4);
}

#[test]
fn pnp_2n3906_high_side_switch() {
    // Emitter 5 V, base 10k to GND, collector -> LED(2 V) -> 220 -> GND.
    // Saturated: Ic = (5 - 0.2 - 2.0) / (1 + 1 + 220) = 12.613 mA, flowing out of the collector.
    // Rows: 1 = 5 V, 2 = GND, 3 = base, 4 = collector, 5 = LED cathode.
    let rig = |base_row_to: u32| {
        build(
            &[
                ("q1", "pnp-2n3906", &[1, 3, 4]),
                ("rb", "r10k", &[base_row_to, 3]),
                ("d1", "led2v", &[4, 5]),
                ("rc", "r220", &[5, 2]),
            ],
            &[("5V", "r1"), ("GND", "r2")],
        )
    };
    let mut c = rig(2);
    let st = solve(&mut c);
    let ic = 2.8 / 222.0;
    near(st.part_outputs["q1"]["ic_ma"], ic * 1e3, 5e-3);
    near(st.component_ma["d1"], ic * 1e3, 5e-3);
    near(v(&c, &st, 4), 5.0 - 0.2 - ic, 5e-3);
    // Base pulled up to 5 V: off.
    let mut c = rig(1);
    let st = solve(&mut c);
    assert!(st.component_ma["d1"].abs() < 1e-6);
}

#[test]
fn emitter_follower_and_darlington_converge() {
    // Emitter follower: collector 5 V, base 10k from 5 V rail via divider 1k/1k? Use base straight on
    // 5 V through 10k (Ib small): Ve = 1k * Ie, Ie = 151 * Ib. Solve: Ib = (5 - 0.65 - Ve) / 10005.
    let mut c = build(
        &[
            ("q1", "npn-2n2222", &[3, 4, 1]),
            ("rb", "r10k", &[1, 4]),
            ("re", "r1k", &[3, 2]),
        ],
        &[("5V", "r1"), ("GND", "r2")],
    );
    let st = solve(&mut c);
    let ve = 4.35 / (1.0 + 10_005.0 / (151.0 * 1000.0));
    near(v(&c, &st, 3), ve, 1e-3);
    // Darlington: two 2N2222, base 470k from 5 V, 220 ohm load to 5 V from Q2 collector. Finite, saturates.
    let mut c = build(
        &[
            ("q1", "npn-2n2222", &[5, 3, 1]),
            ("q2", "npn-2n2222", &[2, 5, 4]),
            ("rb", "r470k", &[1, 3]),
            ("rc", "r220", &[1, 4]),
        ],
        &[("5V", "r1"), ("GND", "r2")],
    );
    let st = solve(&mut c);
    // Ib1 = (5 - 1.3) / 470k = 7.9 uA; 22500 * Ib1 = 177 mA wanted, 5 V / 220 = 22.7 mA available: saturated.
    assert!(v(&c, &st, 4) < 0.4, "{}", v(&c, &st, 4));
    assert!(st.net_voltages.iter().flatten().all(|x| x.is_finite()));
}

// ---------------------------------------------------------------- MOSFETs

#[test]
fn irlz44n_low_side_switch_from_an_mcu_pin() {
    // Gate on D8, drain: 5 V - 220 - LED(2 V, 1 ohm) - drain, source GND. Rows: 1 = 5 V, 2 = GND, 3 = gate
    // (wired to D8), 4 = drain, 5 = LED anode.
    let mut c = build(
        &[
            ("m1", "mosfet-n-irlz44n", &[3, 4, 2]),
            ("rc", "r220", &[1, 5]),
            ("d1", "led2v", &[5, 4]),
        ],
        &[("5V", "r1"), ("GND", "r2"), ("D8", "r3")],
    );
    // HIGH: Vgs = 5 V, Rds(on) = 0.022 ohm: I = 3 / (221 + 0.022) = 13.573 mA.
    let st = solve_d8(&mut c, Some(true));
    let i = 3.0 / 221.022;
    near(st.component_ma["d1"], i * 1e3, 1e-3);
    near(st.component_ma["m1"], i * 1e3, 1e-3);
    near(v(&c, &st, 4), i * 0.022, 0.05);
    assert!(st.part_outputs["m1"]["vgs"] > 4.9);
    // LOW: off (a fresh circuit: `update` skips a solve when the pin bus version repeats).
    let mut c = build(
        &[
            ("m1", "mosfet-n-irlz44n", &[3, 4, 2]),
            ("rc", "r220", &[1, 5]),
            ("d1", "led2v", &[5, 4]),
        ],
        &[("5V", "r1"), ("GND", "r2"), ("D8", "r3")],
    );
    let st = solve_d8(&mut c, Some(false));
    assert!(st.component_ma["d1"].abs() < 1e-6);
    assert!(st.led_brightness["d1"] < 1e-6);
}

#[test]
fn mosfet_2n7000_partial_gate_drive() {
    // Gate on the 3V3 rail (Vgs 3.3 V, Vth 2.1 V: Vov 1.2 V), 100 ohm load from 5 V. kp = 1 / (5 * 2.4).
    // Saturation limit kp/2 * 1.44 = 50 mA, load line wants up to 50 mA: solve the load line exactly.
    let kp = 1.0 / (5.0 * 2.4);
    let vd = drain_v(kp, 1.2, 5.0, 100.0);
    let mut c = build(
        &[
            ("m1", "mosfet-n-2n7000", &[2, 3, 4]),
            ("rc", "r100", &[1, 4]),
        ],
        &[("5V", "r1"), ("GND", "r2"), ("3V3", "r3")],
    );
    let st = solve(&mut c);
    near(v(&c, &st, 4), vd, 1e-3);
    near(st.component_ma["m1"], (5.0 - vd) / 100.0 * 1e3, 1e-3);
    // Fully on (5 V) it pulls the drain much lower than at 3.3 V.
    let mut full = build(
        &[
            ("m1", "mosfet-n-2n7000", &[2, 3, 4]),
            ("rc", "r100", &[1, 4]),
        ],
        &[("5V", "r1"), ("GND", "r2"), ("5V", "r3")],
    );
    let stf = solve(&mut full);
    near(v(&full, &stf, 4), drain_v(kp, 2.9, 5.0, 100.0), 1e-3);
    assert!(v(&full, &stf, 4) < v(&c, &st, 4));
    // Gate at ground: off.
    let mut off = build(
        &[
            ("m1", "mosfet-n-2n7000", &[2, 3, 4]),
            ("rc", "r100", &[1, 4]),
        ],
        &[("5V", "r1"), ("GND", "r2"), ("GND", "r3")],
    );
    let sto = solve(&mut off);
    assert!(sto.component_ma["m1"].abs() < 1e-6);
}

#[test]
fn irf9540_p_channel_high_side_switch() {
    // Source on 5 V, load 100 ohm to GND at the drain. Gate GND: Vgs = -5 V, Vov = 2 V, kp = 1/(0.117*7).
    // Rows: 1 = 5 V, 2 = GND, 3 = gate, 4 = drain.
    let kp = 1.0 / (0.117 * 7.0);
    let rig = |gate: &'static str| {
        build(
            &[
                ("m1", "mosfet-p-irf9540", &[3, 4, 1]),
                ("rl", "r100", &[4, 2]),
            ],
            &[("5V", "r1"), ("GND", "r2"), (gate, "r3")],
        )
    };
    let mut c = rig("GND");
    let st = solve(&mut c);
    // The drain rises from the load side: Vd = 5 - Vds, find Vds on the load line.
    let vds = drain_v(kp, 2.0, 5.0, 100.0);
    near(v(&c, &st, 4), 5.0 - vds, 1e-3);
    assert!(v(&c, &st, 4) > 4.0);
    near(
        st.part_outputs["m1"]["id_ma"],
        (5.0 - vds) / 100.0 * 1e3,
        1e-3,
    );
    // Gate at the source level: off.
    let mut c = rig("5V");
    let st = solve(&mut c);
    assert!(v(&c, &st, 4).abs() < 1e-6);
}

// ---------------------------------------------------------------- op-amp

/// LM358 pins in order: out1, in1-, in1+, gnd, in2+, in2-, out2, vcc. Rows: 1 = 5 V, 2 = GND.
const OA_A: u32 = 10; // out1 row
const OA_M: u32 = 11; // in1- row
const OA_P: u32 = 12; // in1+ row

fn opamp_pins() -> [u32; 8] {
    [OA_A, OA_M, OA_P, 2, 20, 21, 22, 1]
}

#[test]
fn opamp_voltage_follower_and_inputs_do_not_load() {
    // in+ from a 10k/10k divider (2.5 V), out wired to in-: out = 2.5 V * 1e5 / (1e5 + 1) = 2.49998 V,
    // and the divider midpoint stays at exactly 2.5 V (no input current). in2 inputs are grounded.
    let pins = opamp_pins();
    let mut c = build(
        &[
            ("u1", "opamp-lm358", &pins),
            ("ra", "r10k", &[1, OA_P]),
            ("rb", "r10k", &[OA_P, 2]),
        ],
        &[
            ("5V", "r1"),
            ("GND", "r2"),
            ("r10", "r11"),
            ("GND", "r20"),
            ("GND", "r21"),
        ],
    );
    let st = solve(&mut c);
    near(v(&c, &st, OA_A), 2.5, 1e-4);
    near(v(&c, &st, OA_P), 2.5, 1e-6);
    near(st.part_outputs["u1"]["out1_volts"], 2.5, 1e-4);
    // The unused second amplifier with both inputs grounded has zero differential input: its output sits
    // at the middle of its range (1.76 V), finite and quiet.
    near(v(&c, &st, 22), (3.5 + 0.02) / 2.0, 1e-3);
}

#[test]
fn opamp_non_inverting_amplifier_gain_three() {
    // 5 V supply. in+ = a 1 V cell; R1 = 2k out -> in-, R2 = 1k in- -> GND: gain 1 + 2k/1k = 3, out = 3.000 V
    // (loop gain 1e5 / 3: error 0.009 percent, the 50 ohm output resistance sees 3 kohm).
    let pins = opamp_pins();
    let rig = |cell: &str| {
        build(
            &[
                ("u1", "opamp-lm358", &pins),
                ("c1", cell, &[OA_P, 2]),
                ("r1", "r2k", &[OA_A, OA_M]),
                ("r2", "r1k", &[OA_M, 2]),
            ],
            &[("5V", "r1"), ("GND", "r2"), ("GND", "r20"), ("GND", "r21")],
        )
    };
    let mut c = rig("cell1v");
    let st = solve(&mut c);
    near(v(&c, &st, OA_A), 3.0, 5e-4);
    near(v(&c, &st, OA_P), 1.0, 1e-6);
    // A 2.5 V input would want 7.5 V: the output clamps at Vcc - 1.5 V = 3.5 V behind 50 ohm into 3 kohm.
    let mut c = rig("cell2v5");
    let st = solve(&mut c);
    near(v(&c, &st, OA_A), 3.5 * 3000.0 / 3050.0, 1e-4);
}

#[test]
fn opamp_comparator_clamps_to_the_rails() {
    // in+ = 2.5 V from a 10k/10k divider, in- from a cell: 1 V -> output high (3.5 V), 4 V -> low (0.02 V).
    let pins = opamp_pins();
    for (cell, expect) in [("cell1v", 3.5), ("cell4v", 0.02)] {
        let mut c = build(
            &[
                ("u1", "opamp-lm358", &pins),
                ("ra", "r10k", &[1, OA_P]),
                ("rb", "r10k", &[OA_P, 2]),
                ("c1", cell, &[OA_M, 2]),
            ],
            &[("5V", "r1"), ("GND", "r2"), ("GND", "r20"), ("GND", "r21")],
        );
        let st = solve(&mut c);
        // The output drives nothing: exact clamp value.
        near(v(&c, &st, OA_A), expect, 1e-3);
        near(v(&c, &st, OA_P), 2.5, 1e-6);
    }
}

// ---------------------------------------------------------------- LM7805

/// battery plus -> in (row 1), battery minus and regulator gnd on row 2, out on row 3 loaded by `load`.
fn reg_rig(battery: &str, load: &str) -> Circuit {
    build(
        &[
            ("b1", battery, &[1, 2]),
            ("u1", "lm7805", &[1, 2, 3]),
            ("rl", load, &[3, 2]),
        ],
        &[],
    )
}

#[test]
fn lm7805_from_a_9v_battery_into_100_ohm() {
    // Vout = 5 * 100 / (100 + 0.1) = 4.995 V, Iout = 49.95 mA; battery supplies Iout + 5 mA through 1.5 ohm.
    let mut c = reg_rig("battery-9v", "r100");
    let st = solve(&mut c);
    near(v(&c, &st, 3) - v(&c, &st, 2), 4.995, 1e-3);
    near(st.component_ma["rl"], 49.95, 1e-3);
    near(st.component_ma["b1"], 49.95 + 5.0, 1e-3);
    near(st.part_outputs["u1"]["out_volts"], 4.995, 1e-3);
    assert!(st.floating_nets.is_empty());
}

#[test]
fn lm7805_dropout_with_a_6v_pack() {
    // 6 V pack (0.6 ohm): Vout = Vin - 2 - 0.1 * Iout, Vin = 6 - 0.6 * (Iout + 5 mA), Iout = Vout / 100:
    // Vout = 3.997 - 0.7 * Vout / 100 -> 3.9692 V (about 4 V).
    let mut c = reg_rig("battery-4xaa", "r100");
    let st = solve(&mut c);
    near(v(&c, &st, 3) - v(&c, &st, 2), 3.997 / 1.007, 1e-3);
    // Input below the dropout (3 V pack of two AA = 3 V < 2 V + ...): 3 V - 2 V = 1 V out.
    let mut c = reg_rig("battery-2xaa", "r100");
    let st = solve(&mut c);
    let vo = v(&c, &st, 3) - v(&c, &st, 2);
    assert!((0.9..1.0).contains(&vo), "{vo}");
}

#[test]
fn lm7805_12v_into_10_ohm_and_current_limit() {
    // 12 V (0.5 ohm), 10 ohm: 5 * 10 / 10.1 = 4.950 V, 495 mA (below the 1 A limit).
    let mut c = reg_rig("battery-12v", "r10");
    let st = solve(&mut c);
    near(st.component_ma["rl"], 495.0, 1e-3);
    near(v(&c, &st, 3) - v(&c, &st, 2), 4.950, 1e-3);
    // 3 ohm wants 1.65 A: limited to 1 A, output sags to 3 V.
    let mut c = reg_rig("battery-12v", "r3");
    let st = solve(&mut c);
    near(st.component_ma["rl"], 1000.0, 1e-4);
    near(v(&c, &st, 3) - v(&c, &st, 2), 3.0, 1e-4);
    near(st.component_ma["u1"], 1000.0, 1e-4);
}

#[test]
fn lm7805_powers_an_led_from_a_9v_battery_with_common_ground() {
    // Real use: 9 V battery -> 7805 -> 220 ohm + LED to the shared GND, with the Uno's GND on the same row.
    let mut c = build(
        &[
            ("b1", "battery-9v", &[1, 2]),
            ("u1", "lm7805", &[1, 2, 3]),
            ("rl", "r220", &[3, 4]),
            ("d1", "led2v", &[4, 2]),
        ],
        &[("GND", "r2")],
    );
    let st = solve(&mut c);
    // (4.995 - 2.0) / (220 + 1 + 0.1 * ...): about 13.5 mA.
    near(st.component_ma["d1"], (5.0 - 2.0) / 221.1 * 1e3, 5e-3);
    assert!(st.overloaded_sources.is_empty());
}
