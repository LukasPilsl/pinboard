//! K5 timed parts: servo, 74HC595, HC-SR04, rotary encoder, pushbutton bounce, and the timed
//! run loop (exact event cycles, batching independence). The MCU runs `rjmp .-2`; tests drive its
//! pins at exact bus cycles (`set_mcu` stamps the edge at the bus clock).
mod common;
use common::k5::{dnum, rig, rig_many, rig_program, Rig, HZ};

fn us(x: f64) -> u64 {
    (x * 16.0).round() as u64
}

// ---------------- servo ----------------

fn servo() -> Rig {
    rig("servo", &[("signal", "D9"), ("vcc", "5V"), ("gnd", "GND")])
}

/// One 20 ms frame with a `width_us` pulse.
fn frame(r: &mut Rig, width_us: f64) {
    r.pulse(9, us(width_us));
    r.run(us(20_000.0 - width_us));
}

#[test]
fn servo_maps_pulse_width_to_angle() {
    // Arduino Servo library: write(0) = 544 us, write(90) = 1472 us, write(180) = 2400 us.
    for (w, want) in [
        (544.0, 0.0),
        (1472.0, 90.0),
        (2400.0, 180.0),
        (1000.0, 44.0),
    ] {
        let mut r = servo();
        r.run(100);
        for _ in 0..30 {
            frame(&mut r, w);
        }
        let a = r.out("p1", "angle");
        assert!((a - want).abs() < 0.6, "{w} us -> {a}, want {want}");
        assert!((r.out("p1", "pulse_us") - w).abs() < 0.1);
        assert_eq!(r.out("p1", "active"), 1.0);
    }
}

#[test]
fn servo_pulse_width_is_exact_to_a_cycle() {
    let mut r = servo();
    r.run(100);
    r.pulse(9, 24_000); // 1500 us
    r.run(10);
    assert_eq!(r.out("p1", "pulse_us"), 1500.0);
    // 1500 us -> (1500 - 544) / 1856 * 180 = 92.716 deg target.
    let t = r.out("p1", "target");
    assert!((t - 92.716).abs() < 0.01, "{t}");
}

#[test]
fn servo_rate_limit_and_hold() {
    let mut r = servo();
    r.run(100);
    r.pulse(9, us(2400.0)); // target 180, start 90
    r.run(us(20_000.0 - 2400.0));
    // 17.6 ms (after the 2.4 ms pulse) at 600 deg/s = 10.56 deg, not 90.
    let a = r.out("p1", "angle");
    assert!((a - 100.56).abs() < 0.2, "after one frame {a}");
    // Never faster than the limit even over many frames: 0.1 s -> at most 60 deg.
    for _ in 0..4 {
        frame(&mut r, 2400.0);
    }
    let a = r.out("p1", "angle");
    assert!((a - 148.56).abs() < 0.5, "after 0.1 s {a}");
    // Reaches the target and stops.
    for _ in 0..10 {
        frame(&mut r, 2400.0);
    }
    assert!((r.out("p1", "angle") - 180.0).abs() < 1e-9);
    // No pulses: holds, and `active` drops after 100 ms.
    r.run(us(150_000.0));
    assert!((r.out("p1", "angle") - 180.0).abs() < 1e-9);
    assert_eq!(r.out("p1", "active"), 0.0);
}

#[test]
fn servo_ignores_invalid_pulses_and_unpowered() {
    let mut r = servo();
    r.run(100);
    r.pulse(9, us(100.0));
    r.run(us(1000.0));
    r.pulse(9, us(5000.0));
    r.run(us(1000.0));
    assert_eq!(r.out("p1", "target"), -1.0);
    assert_eq!(r.out("p1", "angle"), 90.0);
    // Not powered: wire only the signal.
    let mut u = rig("servo", &[("signal", "D9")]);
    u.run(100);
    for _ in 0..5 {
        frame(&mut u, 2400.0);
    }
    assert_eq!(u.out("p1", "angle"), 90.0);
    assert!(u.out("p1", "angle").is_finite());
}

// ---------------- 74HC595 ----------------

fn hc() -> Rig {
    rig(
        "74hc595",
        &[
            ("ser", "D2"),
            ("srclk", "D3"),
            ("rclk", "D4"),
            ("oe", "D5"),
            ("srclr", "D6"),
            ("vcc", "5V"),
            ("gnd", "GND"),
        ],
    )
}

/// Shift `byte` MSB first (as `shiftOut`), one bit per ~40 cycles.
fn shift_out(r: &mut Rig, ser: u8, clk: u8, byte: u8) {
    for i in (0..8).rev() {
        r.set(ser, byte >> i & 1 == 1);
        r.run(10);
        r.set(clk, true);
        r.run(20);
        r.set(clk, false);
        r.run(10);
    }
}

fn q(r: &Rig, id: &str) -> u8 {
    (0..8).fold(0, |a, i| a | (r.out(id, &format!("q{i}")) as u8) << i)
}

/// Net voltage on pin `name` of part `id`.
fn volts(r: &Rig, pin: &str, hole_row: u32) -> Option<f64> {
    let _ = pin;
    use pinboard_core::circuit::{Hole, Node};
    let node = Node::Hole {
        breadboard: 0,
        hole: Hole::strip('a', hole_row),
    };
    r.c.voltage(r.c.state().unwrap(), &node)
}

fn init595(r: &mut Rig) {
    r.set(5, false); // OE low
    r.set(6, true); // SRCLR high
    r.set(3, false);
    r.set(4, false);
    r.run(100);
}

#[test]
fn hc595_shifts_and_latches() {
    let mut r = hc();
    init595(&mut r);
    shift_out(&mut r, 2, 3, 0b1011_0010);
    assert_eq!(q(&r, "p1"), 0, "outputs must not change before the latch");
    r.pulse(4, 20);
    r.run(10);
    assert_eq!(q(&r, "p1"), 0b1011_0010);
    // Electrical levels: q1 (bit 1 set) high, q0 low, driven through 25 ohm.
    // Pin order: q1 is part pin 0 -> row 1, q0 is pin 9 -> row 10.
    let q1 = volts(&r, "q1", 1).unwrap();
    let q0 = volts(&r, "q0", 10).unwrap();
    assert!((q1 - 5.0).abs() < 1e-6 && q0.abs() < 1e-6, "{q1} {q0}");
    // A second byte only shows after the next latch.
    shift_out(&mut r, 2, 3, 0x0F);
    assert_eq!(q(&r, "p1"), 0b1011_0010);
    r.pulse(4, 20);
    r.run(10);
    assert_eq!(q(&r, "p1"), 0x0F);
}

#[test]
fn hc595_oe_clear_and_unpowered() {
    let mut r = hc();
    init595(&mut r);
    shift_out(&mut r, 2, 3, 0xA5);
    r.pulse(4, 20);
    r.run(10);
    assert_eq!(q(&r, "p1"), 0xA5);
    // OE high: outputs open (floating net), contents kept.
    r.set(5, true);
    r.run(10);
    assert_eq!(q(&r, "p1"), 0);
    assert_eq!(volts(&r, "q0", 10), None, "open output floats");
    r.set(5, false);
    r.run(10);
    assert_eq!(q(&r, "p1"), 0xA5);
    // SRCLR low clears the shift register but not the latch; a latch then loads zeros.
    r.set(6, false);
    r.run(10);
    assert_eq!(q(&r, "p1"), 0xA5);
    r.pulse(4, 20);
    r.run(10);
    assert_eq!(q(&r, "p1"), 0);
    // Clocks while SRCLR is low do not shift.
    shift_out(&mut r, 2, 3, 0xFF);
    r.set(6, true);
    r.pulse(4, 20);
    r.run(10);
    assert_eq!(q(&r, "p1"), 0);
    // Unpowered chip: no outputs, no panic.
    let mut u = rig("74hc595", &[("ser", "D2"), ("srclk", "D3"), ("rclk", "D4")]);
    u.run(100);
    shift_out(&mut u, 2, 3, 0xFF);
    u.pulse(4, 20);
    u.run(10);
    assert_eq!(q(&u, "p1"), 0);
    assert_eq!(volts(&u, "q0", 10), None);
}

#[test]
fn hc595_two_cascaded_via_q7s() {
    let wires_a: &[(&str, &str)] = &[
        ("ser", "D2"),
        ("srclk", "D3"),
        ("rclk", "D4"),
        ("oe", "GND"),
        ("srclr", "5V"),
        ("vcc", "5V"),
        ("gnd", "GND"),
    ];
    let b_wires: &[(&str, &str)] = &[
        ("srclk", "D3"),
        ("rclk", "D4"),
        ("oe", "GND"),
        ("srclr", "5V"),
        ("vcc", "5V"),
        ("gnd", "GND"),
    ];
    let mut r = cascade_rig(wires_a, b_wires);
    r.run(100);
    for byte in [0xC3u8, 0x5A] {
        shift_out(&mut r, 2, 3, byte);
    }
    r.pulse(4, 20);
    r.run(10);
    // First byte ends in B, second in A.
    assert_eq!(q(&r, "a"), 0x5A);
    assert_eq!(q(&r, "b"), 0xC3);
}

/// Two 74HC595 with A.q7s joined to B.ser by a wire.
fn cascade_rig(a: &[(&str, &str)], b: &[(&str, &str)]) -> Rig {
    use pinboard_core::board::Board;
    use pinboard_core::circuit::component_loader::ComponentLibrary;
    use pinboard_core::circuit::{
        BreadboardPreset, BreadboardSpec, Circuit, CircuitSpec, Hole, Node, PlacedComponent, Wire,
    };
    use pinboard_core::cpu::{Cpu, McuConfig};
    use pinboard_core::mcu::Mcu;
    let root = env!("CARGO_MANIFEST_DIR");
    let board = Board::load(format!("{root}/../boards/uno/board.toml")).unwrap();
    let lib = ComponentLibrary::scan(format!("{root}/../components")).unwrap();
    let def = lib.get("74hc595").unwrap();
    let mut wires = Vec::new();
    let mut placed = Vec::new();
    for (k, (id, map)) in [("a", a), ("b", b)].iter().enumerate() {
        let base = 1 + 20 * k as u32;
        let holes = (0..def.pins.len())
            .map(|i| (0usize, Hole::strip('a', base + i as u32)))
            .collect();
        for (i, p) in def.pins.iter().enumerate() {
            if let Some((_, bp)) = map.iter().find(|(pn, _)| *pn == p.name) {
                wires.push(Wire {
                    a: Node::BoardPin((*bp).into()),
                    b: Node::Hole {
                        breadboard: 0,
                        hole: Hole::strip('b', base + i as u32),
                    },
                });
            }
        }
        placed.push(PlacedComponent {
            id: (*id).into(),
            component: "74hc595".into(),
            holes,
        });
    }
    let idx = |n: &str| def.pins.iter().position(|p| p.name == n).unwrap() as u32;
    wires.push(Wire {
        a: Node::Hole {
            breadboard: 0,
            hole: Hole::strip('c', 1 + idx("q7s")),
        },
        b: Node::Hole {
            breadboard: 0,
            hole: Hole::strip('c', 21 + idx("ser")),
        },
    });
    let spec = CircuitSpec {
        breadboards: vec![BreadboardSpec::new(0, BreadboardPreset::Full)],
        wires,
        components: placed,
    };
    let c = Circuit::build(&board, &lib, &spec).unwrap();
    let mut cpu = Cpu::from_config(McuConfig::atmega328p());
    cpu.load_flash(&[0xFF, 0xCF]).unwrap();
    cpu.set_sp(0x8FF);
    Rig {
        c,
        mcu: Mcu::new(cpu, vec![]).unwrap(),
    }
}

// ---------------- HC-SR04 ----------------

fn sr04(cm: f64) -> Rig {
    let mut r = rig(
        "hc-sr04",
        &[
            ("vcc", "5V"),
            ("trig", "D7"),
            ("echo", "D8"),
            ("gnd", "GND"),
        ],
    );
    r.c.set_input("p1", "distance_cm", cm).unwrap();
    r.release(8);
    r.run(100);
    r
}

#[test]
fn hc_sr04_echo_width_matches_distance() {
    for cm in [5.0, 50.0, 300.0] {
        let mut r = sr04(cm);
        let t0 = r.now();
        r.pulse(7, us(10.0) + 2);
        let e = r.watch(8, us(30_000.0), 2);
        assert_eq!(e.len(), 2, "{cm} cm: {e:?}");
        assert!(e[0].1 && !e[1].1);
        let width_us = (e[1].0 - e[0].0) as f64 / 16.0;
        let want = 2.0 * cm / 100.0 / 343.0 * 1e6;
        assert!(
            (width_us - want).abs() < 1.0,
            "{cm} cm: width {width_us} us, want {want}"
        );
        // Rise about 0.3 ms after the trigger fell.
        let delay = (e[0].0 - t0) as f64 / 16.0 - 10.0;
        assert!((delay - 300.0).abs() < 2.0, "delay {delay}");
    }
}

#[test]
fn hc_sr04_ignores_short_trigger_and_busy_retrigger() {
    let mut r = sr04(50.0);
    r.pulse(7, us(5.0));
    assert!(
        r.watch(8, us(5_000.0), 2).is_empty(),
        "5 us trigger must be ignored"
    );
    r.pulse(7, us(10.0) + 2);
    r.run(us(1000.0));
    // Retrigger while the echo is high: ignored, the measurement is not restarted.
    assert!(r.read(8));
    r.pulse(7, us(20.0));
    let e = r.watch(8, us(10_000.0), 2);
    assert_eq!(e.len(), 1, "one fall only: {e:?}");
    let more = r.watch(8, us(30_000.0), 2);
    assert!(more.is_empty(), "no second echo: {more:?}");
    // Unpowered: no echo.
    let mut u = rig("hc-sr04", &[("trig", "D7"), ("echo", "D8")]);
    u.release(8);
    u.run(100);
    u.pulse(7, us(12.0));
    assert!(u.watch(8, us(5_000.0), 2).is_empty());
}

#[test]
fn hc_sr04_distance_input_is_clamped_and_sampled_at_trigger() {
    let mut r = sr04(50.0);
    r.c.set_input("p1", "distance_cm", 0.0).unwrap(); // below minimum: 2 cm
    r.pulse(7, us(10.0) + 2);
    let e = r.watch(8, us(5_000.0), 2);
    let w = (e[1].0 - e[0].0) as f64 / 16.0;
    assert!((w - 2.0 * 2.0 / 100.0 / 343.0 * 1e6).abs() < 1.0, "{w}");
}

// ---------------- encoder ----------------

fn enc() -> Rig {
    let mut r = rig(
        "rotary-encoder",
        &[
            ("clk", "D2"),
            ("dt", "D3"),
            ("sw", "D4"),
            ("vcc", "5V"),
            ("gnd", "GND"),
        ],
    );
    for p in [2, 3, 4] {
        r.release(p);
    }
    r.run(100);
    r
}

/// Independent quadrature decoder: +1 / -1 per valid Gray transition.
fn decode(samples: &[(u64, bool, bool)]) -> i32 {
    let mut pos = 0;
    let mut prev = (true, true);
    for &(_, a, b) in samples {
        let cur = (a, b);
        if cur == prev {
            continue;
        }
        let idx = |s: (bool, bool)| match s {
            (true, true) => 0,
            (false, true) => 1,
            (false, false) => 2,
            (true, false) => 3,
        };
        let d = (idx(cur) - idx(prev) + 4) % 4;
        pos += match d {
            1 => 1,
            3 => -1,
            _ => 0,
        };
        prev = cur;
    }
    pos
}

fn sample_encoder(r: &mut Rig, cycles: u64) -> Vec<(u64, bool, bool)> {
    let end = r.now() + cycles;
    let mut v = Vec::new();
    while r.now() < end {
        r.run(2);
        v.push((r.now(), r.read(2), r.read(3)));
    }
    v
}

#[test]
fn encoder_step_gives_quadrature_a_leading_b() {
    let mut r = enc();
    r.c.set_input("p1", "position", 51.0).unwrap();
    let s = sample_encoder(&mut r, us(8_000.0));
    // Distinct states in order: (A,B) 11 -> 01 -> 00 -> 10 -> 11, A falling first.
    let mut seq: Vec<(bool, bool)> = Vec::new();
    for &(_, a, b) in &s {
        if seq.last() != Some(&(a, b)) {
            seq.push((a, b));
        }
    }
    assert_eq!(
        seq,
        vec![
            (true, true),
            (false, true),
            (false, false),
            (true, false),
            (true, true)
        ]
    );
    assert_eq!(decode(&s), 4, "four Gray transitions = one detent");
    // Transitions are step_us apart (1 ms) in simulation time.
    let times: Vec<u64> = s
        .windows(2)
        .filter(|w| (w[0].1, w[0].2) != (w[1].1, w[1].2))
        .map(|w| w[1].0)
        .collect();
    for w in times.windows(2) {
        let d = (w[1] - w[0]) as f64 / 16.0;
        assert!((d - 1000.0).abs() < 1.0, "{d}");
    }
    // CCW three detents.
    r.c.set_input("p1", "position", 48.0).unwrap();
    let s = sample_encoder(&mut r, us(15_000.0));
    assert_eq!(decode(&s), -12);
}

#[test]
fn encoder_button_pulls_sw_low() {
    let mut r = enc();
    r.run(100);
    assert!(r.read(4));
    r.c.set_input("p1", "pressed", 1.0).unwrap();
    r.run(100);
    assert!(!r.read(4));
    r.c.set_input("p1", "pressed", 0.0).unwrap();
    r.run(100);
    assert!(r.read(4));
}

// ---------------- pushbutton bounce ----------------

fn button(id_seed: &str, ms: f64) -> Rig {
    let mut r = rig_many(&[(id_seed, "pushbutton", &[("a1", "D2"), ("b1", "GND")][..])]);
    // Pull-up on the MCU side so a closed button reads low.
    r.mcu.with_pins(|p| p.set_mcu(2, false, true, true));
    r.run(100);
    r.c.set_input(id_seed, "bounce_ms", ms).unwrap();
    r
}

fn chatter(id: &str, ms: f64) -> Vec<(u64, bool)> {
    let mut r = button(id, ms);
    let t0 = r.now();
    r.c.set_input(id, "pressed", 1.0).unwrap();
    r.watch(2, us(ms * 1000.0 * 2.0 + 1000.0), 2)
        .into_iter()
        .map(|(t, l)| (t - t0, l))
        .collect()
}

#[test]
fn bounce_is_seeded_deterministic_and_bounded() {
    let a = chatter("btn1", 5.0);
    let b = chatter("btn1", 5.0);
    assert_eq!(a, b, "same id, same chatter");
    assert!(!a.is_empty() && a.len() % 2 == 1, "{a:?}");
    assert!(!a.last().unwrap().1, "ends pressed (low)");
    assert!(
        a.last().unwrap().0 <= us(5000.0) + 8,
        "within bounce_ms: {a:?}"
    );
    let c = chatter("btn2", 5.0);
    let d = chatter("btn3", 5.0);
    assert!(a != c || a != d, "different ids should differ");
}

#[test]
fn bounce_off_by_default_changes_nothing() {
    let a = chatter("btn1", 0.0);
    assert_eq!(a.len(), 1, "{a:?}");
    assert!(a[0].0 <= 8);
}

// ---------------- exactness and batching ----------------

#[test]
fn scheduled_edge_lands_within_one_instruction_of_its_cycle() {
    let mut r = sr04(50.0);
    r.pulse(7, us(10.0) + 2);
    let fall = r.now();
    let e = r.watch(8, us(10_000.0), 1);
    // Echo rises at fall + 300 us exactly; the MCU sees it at the next instruction boundary.
    let want = fall + us(300.0);
    let got = e[0].0;
    assert!(got >= want && got - want <= 4, "rise {got} vs {want}");
    let width = us(2.0 * 50.0 / 100.0 / 343.0 * 1e6);
    assert!(
        (e[1].0 as i64 - (want + width) as i64).abs() <= 4 + 2,
        "fall {} vs {}",
        e[1].0,
        want + width
    );
}

#[test]
fn run_split_does_not_change_the_outcome() {
    // Same stimulus, different chunking of the run calls: identical echo edges and servo angle.
    let go = |step: u64| {
        let mut r = sr04(123.0);
        r.pulse(7, us(10.0) + 2);
        r.run(step);
        let ev = r.c.next_event();
        (r.watch(8, us(20_000.0), step), ev)
    };
    let (a, ta) = go(2);
    let (b, tb) = go(2_000);
    let (c, tc) = go(777);
    assert_eq!(ta, tb, "scheduled echo cycle must not depend on chunking");
    assert_eq!(ta, tc);
    assert_eq!(a.len(), 2);
    // The edge the MCU sees is quantised to a call boundary only in the 'seen at' clock; the
    // part's own schedule is identical, so the visible width matches to the call step.
    let w = |e: &Vec<(u64, bool)>| e[1].0 - e[0].0;
    assert!((w(&a) as i64 - w(&b) as i64).abs() <= 2_000);
    assert!((w(&a) as i64 - w(&c) as i64).abs() <= 777);
    let _ = (HZ, dnum("D1"));
}

// ---------------- review fixes ----------------

#[test]
fn servo_pins_are_in_lead_order_gnd_vcc_signal() {
    use pinboard_core::circuit::component_loader::ComponentLibrary;
    let lib =
        ComponentLibrary::scan(format!("{}/../components", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let def = lib.get("servo").unwrap();
    let names: Vec<&str> = def.pins.iter().map(|p| p.name.as_str()).collect();
    // Brown, red, orange: the SG90 / `Servo` connector order, so a 3-pin header lands right.
    assert_eq!(names, ["gnd", "vcc", "signal"]);
    let xs: Vec<f64> = def.pins.iter().map(|p| p.x_mm).collect();
    assert!(
        xs.windows(2).all(|w| (w[1] - w[0] - 2.54).abs() < 1e-9),
        "{xs:?}"
    );
}

#[test]
fn encoder_input_after_plain_idle_is_dated_now_not_at_the_last_timed_run() {
    // The idle encoder is not timed-active, so the engine runs the plain path (`run_cycles` +
    // `update`). The input must still be dated at the present bus cycle.
    let mut r = enc();
    r.mcu.run_cycles(1_000_000).unwrap();
    r.c.update_mcu(&r.mcu).unwrap();
    r.c.set_input("p1", "position", 51.0).unwrap();
    let s = sample_encoder(&mut r, us(8_000.0));
    assert_eq!(decode(&s), 4, "one detent must be visible to the MCU");
    let times: Vec<u64> = s
        .windows(2)
        .filter(|w| (w[0].1, w[0].2) != (w[1].1, w[1].2))
        .map(|w| w[1].0)
        .collect();
    assert_eq!(times.len(), 4);
    for w in times.windows(2) {
        let d = (w[1] - w[0]) as f64 / 16.0;
        assert!((d - 1000.0).abs() < 1.0, "{d}");
    }
}

#[test]
fn encoder_input_after_sync_clock_is_dated_now() {
    // The engine calls `sync_clock` before injecting an input between runs.
    let mut r = enc();
    r.mcu.run_cycles(1_000_000).unwrap();
    let now = r.now();
    r.c.sync_clock(now);
    r.c.set_input("p1", "position", 49.0).unwrap();
    assert_eq!(r.c.next_event(), Some(now + us(1000.0)));
}

#[test]
fn pushbutton_bounce_after_plain_idle_still_chatters() {
    let mut r = button("btn1", 5.0);
    r.mcu.run_cycles(1_000_000).unwrap();
    r.c.update_mcu(&r.mcu).unwrap();
    let t0 = r.now();
    r.c.set_input("btn1", "pressed", 1.0).unwrap();
    let e: Vec<(u64, bool)> = r
        .watch(2, us(11_000.0), 2)
        .into_iter()
        .map(|(t, l)| (t - t0, l))
        .collect();
    assert!(e.len() >= 3 && e.len() % 2 == 1, "chatter expected: {e:?}");
    assert!(
        e[0].0 <= us(5000.0) + 8,
        "first edge within bounce_ms: {e:?}"
    );
}

/// 74HC595 on the board's 3V3 pin; SER arrives through a 1:1 divider (2.5 V when D2 is high),
/// below 0.6 * 5 V but above 0.6 * 3.3 V.
fn hc3v3() -> Rig {
    rig_many(&[
        (
            "p1",
            "74hc595",
            &[
                ("ser", "A0"),
                ("srclk", "D3"),
                ("rclk", "D4"),
                ("oe", "D5"),
                ("srclr", "D6"),
                ("vcc", "3V3"),
                ("gnd", "GND"),
            ][..],
        ),
        ("r1", "resistor", &[("a", "D2"), ("b", "A0")][..]),
        ("r2", "resistor", &[("a", "A0"), ("b", "GND")][..]),
    ])
}

#[test]
fn hc595_on_3v3_outputs_3v3_and_uses_its_own_thresholds() {
    let mut r = hc3v3();
    init595(&mut r);
    shift_out(&mut r, 2, 3, 0b1011_0010);
    r.pulse(4, 20);
    r.run(10);
    assert_eq!(q(&r, "p1"), 0b1011_0010, "2.5 V is a high for a 3.3 V part");
    let q1 = volts(&r, "q1", 1).unwrap();
    let q0 = volts(&r, "q0", 10).unwrap();
    assert!((q1 - 3.3).abs() < 0.05 && q0.abs() < 1e-3, "{q1} {q0}");
}

#[test]
fn hc595_on_5v_still_outputs_5v() {
    let mut r = hc();
    init595(&mut r);
    shift_out(&mut r, 2, 3, 0xFF);
    r.pulse(4, 20);
    r.run(10);
    let q1 = volts(&r, "q1", 1).unwrap();
    assert!((q1 - 5.0).abs() < 1e-3, "{q1}");
}

#[test]
fn encoder_on_3v3_pulls_up_to_its_own_supply() {
    let mut r = rig(
        "rotary-encoder",
        &[
            ("clk", "D2"),
            ("dt", "D3"),
            ("sw", "D4"),
            ("vcc", "3V3"),
            ("gnd", "GND"),
        ],
    );
    for p in [2, 3, 4] {
        r.release(p);
    }
    r.run(100);
    let v = volts(&r, "clk", 1).unwrap();
    assert!((v - 3.3).abs() < 0.05, "{v}");
}

/// The MCU triggers itself (D7 high for 180 cycles = 11 us) and then polls D8 (echo): PD2 toggles
/// at the cycle the MCU itself sees the echo rise, and again when it falls. The trigger falls
/// inside a run call, so the sensor learns of it only while replaying the edge log.
const ECHO_WATCH: [u8; 28] = [
    0x52, 0x9A, 0x57, 0x9A, 0x5F, 0x9A, 0x0C, 0xE3, 0x0A, 0x95, 0xF1, 0xF7, 0x5F, 0x98, 0x18, 0x9B,
    0xFE, 0xCF, 0x4A, 0x9A, 0x18, 0x99, 0xFE, 0xCF, 0x4A, 0x9A, 0xFF, 0xCF,
];

#[test]
fn hc_sr04_mcu_view_is_exact_for_any_call_length() {
    // What the MCU itself reads on the echo pin (not just what a call returns) must not depend
    // on the call length, also for calls longer than the sensor's trigger-to-echo latency
    // (4800 cycles): the loop never runs the MCU past a change it has yet to learn about.
    let go = |step: u64| {
        let mut r = rig_program(
            &[(
                "p1",
                "hc-sr04",
                &[
                    ("vcc", "5V"),
                    ("trig", "D7"),
                    ("echo", "D8"),
                    ("gnd", "GND"),
                ][..],
            )],
            &ECHO_WATCH,
            true,
        );
        r.c.set_keep_edges(true);
        r.c.set_input("p1", "distance_cm", 123.0).unwrap();
        r.release(8);
        r.run(100);
        let end = r.now() + us(20_000.0);
        let mut seen = Vec::new();
        while r.now() < end {
            r.run(step);
            seen.extend(
                r.c.take_kept_edges()
                    .into_iter()
                    .filter(|e| e.pin == 2)
                    .map(|e| (e.at, e.state.out_level)),
            );
        }
        seen
    };
    let reference = go(1);
    assert!(
        reference.len() >= 3,
        "MCU must see rise and fall: {reference:?}"
    );
    for step in [37, 777, 4000, 5000, 100_000] {
        assert_eq!(go(step), reference, "split {step}");
    }
}
