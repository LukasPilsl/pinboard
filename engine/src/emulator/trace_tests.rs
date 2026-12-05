//! Trace acquisition through the real emulator worker (no thread): known firmware, known circuit,
//! frequency / duty / period measured from the recorded buffer.
use super::*;
use crate::trace::TraceChannel;
use pinboard_core::circuit::{
    BreadboardPreset, BreadboardSpec, Hole, PlacedComponent, Polarity, RailSide, Wire,
};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..")
}
fn strip(c: char, r: u32) -> Node {
    Node::Hole {
        breadboard: 0,
        hole: Hole::strip(c, r),
    }
}
fn rail(i: u32) -> Node {
    Node::Hole {
        breadboard: 0,
        hole: Hole::rail(RailSide::Bottom, Polarity::Minus, i),
    }
}
fn bp(n: &str) -> Node {
    Node::BoardPin(n.into())
}
fn wire(a: Node, b: Node) -> Wire {
    Wire { a, b }
}
fn part(id: &str, c: &str, h: &[(char, u32)]) -> PlacedComponent {
    PlacedComponent {
        id: id.into(),
        component: c.into(),
        holes: h.iter().map(|&(c, r)| (0, Hole::strip(c, r))).collect(),
    }
}
/// D13 -> LED -> 220 ohm -> GND (a10 = D13 net, a11 = between LED and resistor).
fn led_spec() -> CircuitSpec {
    CircuitSpec {
        breadboards: vec![BreadboardSpec::new(0, BreadboardPreset::Full)],
        wires: vec![
            wire(bp("D13"), strip('a', 10)),
            wire(bp("GND"), rail(0)),
            wire(strip('a', 14), rail(3)),
        ],
        components: vec![
            part("led1", "led", &[('b', 10), ('b', 11)]),
            part("r1", "resistor", &[('c', 11), ('c', 14)]),
        ],
    }
}
/// D9 and D5 each through a resistor to GND.
fn pwm_spec() -> CircuitSpec {
    CircuitSpec {
        breadboards: vec![BreadboardSpec::new(0, BreadboardPreset::Full)],
        wires: vec![
            wire(bp("D9"), strip('a', 10)),
            wire(bp("D5"), strip('a', 20)),
            wire(bp("GND"), rail(0)),
            wire(strip('a', 13), rail(3)),
            wire(strip('a', 23), rail(4)),
        ],
        components: vec![
            part("r1", "resistor", &[('c', 10), ('c', 13)]),
            part("r2", "resistor", &[('c', 20), ('c', 23)]),
        ],
    }
}
fn hex(name: &str) -> String {
    std::fs::read_to_string(root().join(format!("firmware/out/{name}_uno.hex"))).unwrap()
}
fn worker(spec: CircuitSpec, fw: &str, probes: &[(&str, Node)]) -> Worker {
    let mut w = Worker::new(Arc::new(Mutex::new(Snapshot::default())));
    w.handle(Command::SetCircuit {
        spec: Box::new(spec),
        extra: vec![],
    });
    w.handle(Command::Load {
        board_toml: root().join("boards/uno/board.toml"),
        hex: hex(fw),
    });
    assert!(w.snap.circuit_error.is_none(), "{:?}", w.snap.circuit_error);
    w.handle(Command::SetTrace(
        probes
            .iter()
            .map(|(k, n)| (k.to_string(), n.clone()))
            .collect(),
    ));
    w.handle(Command::SetSpeed(MAX_SPEED));
    w.handle(Command::Run);
    w
}
fn run_until(w: &mut Worker, sim_s: f64) {
    let t = Instant::now();
    while w.store().now_cycles() < (sim_s * CLOCK_HZ) as u64 {
        w.slice();
        assert!(t.elapsed() < Duration::from_secs(90), "too slow");
    }
}
fn pull(w: &Worker, window_s: f64) -> Vec<TraceChannel> {
    w.store().pull(window_s, 2000, None).channels
}

struct Meas {
    freq: f64,
    duty: f64,
    edges: usize,
}
/// Frequency and duty over whole periods (first to last rising edge) at the mid level.
fn measure(c: &TraceChannel) -> Meas {
    let vs: Vec<f32> = c.v.iter().flatten().copied().collect();
    let (lo, hi) = vs
        .iter()
        .fold((f32::MAX, f32::MIN), |(a, b), &v| (a.min(v), b.max(v)));
    let mid = (lo + hi) / 2.0;
    let hi_at = |i: usize| c.v[i].is_some_and(|v| v > mid);
    let mut rises = Vec::new();
    for i in 0..c.t.len() - 1 {
        if !hi_at(i) && hi_at(i + 1) {
            rises.push(c.t[i + 1]);
        }
    }
    let (first, last) = (rises[0], *rises.last().unwrap());
    let mut high = 0.0;
    for i in 0..c.t.len() - 1 {
        if c.t[i] >= first && c.t[i + 1] <= last && hi_at(i) {
            high += c.t[i + 1] - c.t[i];
        }
    }
    Meas {
        freq: (rises.len() - 1) as f64 / (last - first),
        duty: high / (last - first),
        edges: rises.len(),
    }
}

#[test]
fn blink_d13_has_the_exact_period_in_sim_time() {
    let mut w = worker(led_spec(), "blink_classic", &[("d13", bp("D13"))]);
    run_until(&mut w, 6.2);
    let c = &pull(&w, 10.0)[0];
    // delay(1000) high, delay(1000) low: period 2.000 s plus a few cycles of loop overhead.
    let m = measure(c);
    assert!(m.edges >= 3, "{} rising edges", m.edges);
    assert!(
        (1.0 / m.freq - 2.0).abs() < 0.002,
        "period {} s",
        1.0 / m.freq
    );
    assert!((m.duty - 0.5).abs() < 0.001, "duty {}", m.duty);
    // Timestamps are real edge times: the first transition lands at 1 s.
    let edge = c.t.iter().find(|&&t| t > 0.5).unwrap();
    assert!((edge - 1.0).abs() < 0.001, "first edge at {edge} s");
    assert!(
        w.store().len(0) < 20,
        "change-only: {} samples",
        w.store().len(0)
    );
    println!("trace blink: period {:.6} s", 1.0 / m.freq);
}

#[test]
fn led_resistor_levels_on_d13() {
    let mut w = worker(
        led_spec(),
        "blink_classic",
        &[("d13", bp("D13")), ("mid", strip('a', 11))],
    );
    run_until(&mut w, 2.5);
    let ch = pull(&w, 3.0);
    let vals = |c: &TraceChannel| -> Vec<f32> { c.v.iter().flatten().copied().collect() };
    let (d13, mid) = (vals(&ch[0]), vals(&ch[1]));
    let max = |v: &[f32]| v.iter().cloned().fold(f32::MIN, f32::max);
    let min = |v: &[f32]| v.iter().cloned().fold(f32::MAX, f32::min);
    assert!(max(&d13) > 4.5 && max(&d13) < 5.1, "D13 high {}", max(&d13));
    assert!(min(&d13) < 0.1, "D13 low {}", min(&d13));
    // Between LED and resistor: the LED's forward drop below the pin when lit.
    assert!(max(&mid) > 2.0 && max(&mid) < 4.0, "node {}", max(&mid));
    assert!(min(&mid) < 0.2);
}

#[test]
fn pwm_frequency_and_duty_from_the_buffer() {
    // millis_pwm: analogWrite(9, 64) on Timer1 (phase-correct, 490 Hz), analogWrite(5, 128)
    // on Timer0 (fast PWM, 976 Hz).
    let mut w = worker(
        pwm_spec(),
        "millis_pwm",
        &[("d9", bp("D9")), ("d5", bp("D5"))],
    );
    run_until(&mut w, 0.3);
    let ch = pull(&w, 0.25);
    let (a, b) = (measure(&ch[0]), measure(&ch[1]));
    println!(
        "trace PWM: D9 {:.2} Hz duty {:.4}; D5 {:.2} Hz duty {:.4}",
        a.freq, a.duty, b.freq, b.duty
    );
    assert!(
        (a.freq - 490.2).abs() / 490.2 < 0.01,
        "D9 {} Hz ({} edges)",
        a.freq,
        a.edges
    );
    assert!((a.duty - 64.0 / 255.0).abs() < 0.02, "D9 duty {}", a.duty);
    assert!(
        (b.freq - 976.56).abs() / 976.56 < 0.01,
        "D5 {} Hz ({} edges)",
        b.freq,
        b.edges
    );
    assert!((b.duty - 0.504).abs() < 0.02, "D5 duty {}", b.duty);
    // Edge-exact: successive rising edges of Timer0 PWM are 1024 cycles * 16 = 1.024 ms apart to
    // within a few cycles, not jittered by the 125 us chunk.
    let c = &ch[1];
    let mid = 2.5;
    let rises: Vec<f64> = (0..c.t.len() - 1)
        .filter(|&i| c.v[i].is_some_and(|v| v < mid) && c.v[i + 1].is_some_and(|v| v > mid))
        .map(|i| c.t[i + 1])
        .collect();
    let d: Vec<f64> = rises.windows(2).map(|w| w[1] - w[0]).collect();
    let (lo, hi) = d
        .iter()
        .fold((f64::MAX, f64::MIN), |(l, h), &x| (l.min(x), h.max(x)));
    assert!(
        d.len() > 100 && hi - lo < 2e-6,
        "edge jitter {} us",
        (hi - lo) * 1e6
    );
}

#[test]
fn reset_bumps_epoch_and_time_restarts() {
    let mut w = worker(led_spec(), "blink_classic", &[("d13", bp("D13"))]);
    run_until(&mut w, 1.2);
    let e = w.store().epoch();
    assert!(w.store().pull(2.0, 100, None).t_end >= 1.2);
    w.handle(Command::Reset);
    let after = w.store().pull(2.0, 100, None);
    assert_eq!(after.epoch, e + 1);
    assert!(after.t_end < 0.01, "time restarts: {}", after.t_end);
    // Samples keep coming after the reset, monotonic.
    run_until(&mut w, 0.2);
    let c = &pull(&w, 1.0)[0];
    assert!(c.t.windows(2).all(|p| p[0] <= p[1]));
    assert!(c.t.iter().all(|&t| t < 0.5));
}

#[test]
fn off_records_nothing_and_on_off_on_works() {
    let mut w = worker(led_spec(), "blink_classic", &[("d13", bp("D13"))]);
    run_until(&mut w, 0.1);
    w.handle(Command::SetTrace(vec![]));
    assert!(w.tracer.is_none());
    // The pin bus stopped logging edges.
    assert!(w
        .session
        .as_ref()
        .unwrap()
        .mcu
        .with_pins(|p| p.take_edges())
        .is_empty());
    let t = w.store().now_cycles();
    let cycles = w.session.as_ref().unwrap().mcu.cpu.cycles;
    while w.session.as_ref().unwrap().mcu.cpu.cycles < cycles + 1_600_000 {
        w.slice();
    }
    assert_eq!(w.store().now_cycles(), t, "nothing recorded while off");
    assert!(w.store().pull(1.0, 10, None).channels.is_empty());
    w.handle(Command::SetTrace(vec![("d13".into(), bp("D13"))]));
    let now = w.session.as_ref().unwrap().mcu.cpu.cycles as f64 / CLOCK_HZ;
    run_until(&mut w, now + 0.05);
    let c = &pull(&w, 0.03)[0];
    assert!(
        !c.t.is_empty() && c.t[0] > now - 0.001,
        "{:?} vs {now}",
        c.t
    );
}

#[test]
fn without_a_circuit_nodes_read_open_and_nothing_panics() {
    let mut w = Worker::new(Arc::new(Mutex::new(Snapshot::default())));
    w.handle(Command::SetTrace(vec![("a".into(), bp("D13"))]));
    w.handle(Command::Load {
        board_toml: root().join("boards/uno/board.toml"),
        hex: hex("blink_classic"),
    });
    w.handle(Command::SetSpeed(MAX_SPEED));
    w.handle(Command::Run);
    run_until(&mut w, 0.05);
    let c = &pull(&w, 1.0)[0];
    assert!(c.v.iter().all(|v| v.is_none()));
}

/// A board with a breadboard and nothing placed or wired.
fn empty_spec() -> CircuitSpec {
    CircuitSpec {
        breadboards: vec![BreadboardSpec::new(0, BreadboardPreset::Full)],
        wires: vec![],
        components: vec![],
    }
}

/// Level of a step-function channel at `t` seconds.
fn level_at(c: &TraceChannel, t: f64) -> Option<f32> {
    let i = c.t.partition_point(|&x| x <= t).checked_sub(1)?;
    c.v[i]
}

#[test]
fn bare_d13_shows_the_driven_level_with_nothing_attached() {
    let mut w = worker(empty_spec(), "blink_classic", &[("d13", bp("D13"))]);
    run_until(&mut w, 2.5);
    let c = &pull(&w, 3.0)[0];
    let vs: Vec<f32> = c.v.iter().flatten().copied().collect();
    assert!(vs.contains(&5.0) && vs.contains(&0.0), "{vs:?}");
    assert!(vs.iter().all(|&v| v == 0.0 || v == 5.0), "{vs:?}");
    // Open only before the sketch makes D13 an output (the first sample).
    assert!(c.v[1..].iter().all(Option::is_some), "open: {:?}", c.v);
    // The multimeter path (Snapshot probe voltage) agrees.
    w.handle(probes_cmd(&[("d13", bp("D13"))]));
    assert!(w.snap.probe_voltages["d13"].is_some());
}

fn probes_cmd(list: &[(&str, Node)]) -> Command {
    Command::SetProbes(
        list.iter()
            .map(|(k, n)| (k.to_string(), n.clone()))
            .collect(),
    )
}

#[test]
fn serial_hello_frames_decode_from_the_d1_trace() {
    // Real Arduino firmware: Serial.begin(9600); Serial.println("Hello 42") every 100 ms.
    let mut w = worker(empty_spec(), "serial_hello", &[("tx", bp("D1"))]);
    run_until(&mut w, 0.25);
    let c = &pull(&w, 1.0)[0];
    let bit = 104.0 * 16.0 / CLOCK_HZ; // UBRR = 103: 1664 cycles
    let end = w.store().now_cycles() as f64 / CLOCK_HZ;
    let low = |t: f64| level_at(c, t).is_some_and(|v| v < 2.5);
    let mut bytes = Vec::new();
    let mut t = c.t[0];
    while t < end - 10.0 * bit {
        // Next falling edge of the idle-high line starts a frame.
        let Some(start) =
            c.t.iter()
                .copied()
                .find(|&x| x > t && low(x + bit * 0.01) && !low(x - bit * 0.01))
        else {
            break;
        };
        let mut b = 0u8;
        for k in 0..8 {
            if !low(start + (k as f64 + 1.5) * bit) {
                b |= 1 << k;
            }
        }
        assert!(!low(start + 9.5 * bit), "stop bit high after {b:#04x}");
        bytes.push(b);
        t = start + 9.9 * bit;
    }
    let text = String::from_utf8_lossy(&bytes).into_owned();
    assert!(text.starts_with("Hello 42\r\n"), "decoded {text:?}");
    // Edge times are exact multiples of the bit time from the start bit.
    let first_fall =
        c.t.iter()
            .copied()
            .find(|&x| level_at(c, x + bit * 0.01).is_some_and(|v| v < 2.5) && x > 0.0)
            .unwrap();
    let rel: Vec<f64> =
        c.t.iter()
            .filter(|&&x| x >= first_fall && x < first_fall + 9.9 * bit)
            .map(|&x| (x - first_fall) / bit)
            .collect();
    assert!(
        rel.iter().all(|r| (r - r.round()).abs() < 1e-3),
        "edges off the bit grid: {rel:?}"
    );
}

/// Idle overhead: throughput of blink at max speed with the scope off vs on. Run with
/// `cargo test -p pinboard-engine bench_trace_overhead --release -- --ignored --nocapture`.
#[test]
#[ignore]
fn bench_trace_overhead() {
    fn rate(trace: bool) -> f64 {
        let mut w = worker(led_spec(), "blink_classic", &[("d13", bp("D13"))]);
        if !trace {
            w.handle(Command::SetTrace(vec![]));
        }
        let t = Instant::now();
        let c0 = w.session.as_ref().unwrap().mcu.cpu.cycles;
        while t.elapsed() < Duration::from_secs(3) {
            w.slice();
        }
        (w.session.as_ref().unwrap().mcu.cpu.cycles - c0) as f64 / t.elapsed().as_secs_f64() / 1e6
    }
    let (mut off, mut on) = (Vec::new(), Vec::new());
    for _ in 0..3 {
        off.push(rate(false));
        on.push(rate(true));
    }
    println!("blink max speed Mcycles/s  trace off: {off:.1?}  trace on: {on:.1?}");
}

// ---- K5 timed parts through the real engine ----

/// Times (s) at which a channel crosses the mid level (or flips between open and driven).
fn transitions(c: &TraceChannel) -> Vec<f64> {
    let mut out = Vec::new();
    let mut last: Option<bool> = None;
    for (&t, v) in c.t.iter().zip(&c.v) {
        let lvl = v.map(|x| x > 2.5);
        if t > 0.0 && last.is_some() && lvl != last {
            out.push(t);
        }
        last = lvl;
    }
    out
}

fn enc_spec() -> CircuitSpec {
    CircuitSpec {
        breadboards: vec![BreadboardSpec::new(0, BreadboardPreset::Full)],
        wires: vec![
            wire(bp("D2"), strip('a', 10)),
            wire(bp("D3"), strip('a', 11)),
            wire(bp("D4"), strip('a', 12)),
            wire(bp("5V"), strip('a', 13)),
            wire(bp("GND"), strip('a', 14)),
        ],
        components: vec![part(
            "enc1",
            "rotary-encoder",
            &[('b', 10), ('b', 11), ('b', 12), ('b', 13), ('b', 14)],
        )],
    }
}

fn sim_now(w: &Worker) -> f64 {
    w.store().now_cycles() as f64 / CLOCK_HZ
}

fn set_input(w: &mut Worker, id: &str, input: &str, value: f64) {
    w.handle(Command::SetInput {
        component_id: id.into(),
        input: input.into(),
        value,
    });
}

#[test]
fn encoder_turn_after_a_long_idle_reaches_the_pins_with_exact_spacing() {
    let mut w = worker(
        enc_spec(),
        "blink_classic",
        &[("a", bp("D2")), ("b", bp("D3"))],
    );
    // The idle encoder is not timed-active: the engine runs the plain path for half a second.
    run_until(&mut w, 0.5);
    let t0 = sim_now(&w);
    set_input(&mut w, "enc1", "position", 52.0); // two detents clockwise
    run_until(&mut w, t0 + 0.03);
    let ch = pull(&w, 0.05);
    let (a, b) = (transitions(&ch[0]), transitions(&ch[1]));
    assert_eq!((a.len(), b.len()), (4, 4), "A {a:?} B {b:?}");
    // Eight transitions 1 ms apart starting 1 ms after the turn: A falls first, B follows 1 ms
    // later (the scope samples part-driven nets every 125 us).
    let tol = 0.0004;
    for (i, &t) in a.iter().enumerate() {
        let want = t0 + 0.001 + 0.002 * i as f64;
        assert!((t - want).abs() < tol, "A[{i}] at {t}, want {want}");
    }
    for (i, &t) in b.iter().enumerate() {
        let want = t0 + 0.002 + 0.002 * i as f64;
        assert!((t - want).abs() < tol, "B[{i}] at {t}, want {want}");
    }
}

fn button_spec() -> CircuitSpec {
    CircuitSpec {
        breadboards: vec![BreadboardSpec::new(0, BreadboardPreset::Full)],
        wires: vec![
            wire(bp("D2"), strip('a', 10)),
            wire(bp("5V"), strip('a', 30)),
            wire(bp("GND"), strip('a', 20)),
        ],
        components: vec![
            part(
                "btn1",
                "pushbutton",
                &[('b', 10), ('b', 11), ('b', 20), ('b', 21)],
            ),
            part("pull", "resistor", &[('c', 10), ('c', 30)]),
        ],
    }
}

#[test]
fn pushbutton_bounce_after_a_long_idle_chatters_on_the_pin() {
    let mut w = worker(button_spec(), "blink_classic", &[("d2", bp("D2"))]);
    set_input(&mut w, "btn1", "bounce_ms", 5.0);
    run_until(&mut w, 0.5);
    let t0 = sim_now(&w);
    set_input(&mut w, "btn1", "pressed", 1.0);
    run_until(&mut w, t0 + 0.03);
    let ch = pull(&w, 0.05);
    let tr: Vec<f64> = transitions(&ch[0])
        .into_iter()
        .filter(|&t| t > t0)
        .collect();
    assert!(tr.len() >= 3, "seeded chatter expected, got {tr:?}");
    assert!(
        tr.iter().all(|&t| t - t0 < 0.0065),
        "chatter stays inside bounce_ms: {tr:?}"
    );
    assert!(
        level_at(&ch[0], t0 + 0.02).is_some_and(|v| v < 2.5),
        "settles pressed (low)"
    );
}

/// Servo on D9 (lead order gnd, vcc, signal).
fn servo_spec() -> CircuitSpec {
    CircuitSpec {
        breadboards: vec![BreadboardSpec::new(0, BreadboardPreset::Full)],
        wires: vec![
            wire(bp("GND"), strip('a', 10)),
            wire(bp("5V"), strip('a', 11)),
            wire(bp("D9"), strip('a', 12)),
        ],
        components: vec![part("s1", "servo", &[('b', 10), ('b', 11), ('b', 12)])],
    }
}

/// Like `run_until` but by CPU cycles (the trace store only advances while a scope is on).
fn run_cpu_until(w: &mut Worker, sim_s: f64) {
    let t = Instant::now();
    while (w.session.as_ref().unwrap().mcu.cpu.cycles as f64) < sim_s * CLOCK_HZ {
        w.slice();
        assert!(t.elapsed() < Duration::from_secs(90), "too slow");
    }
}

fn log_state(w: &Worker) -> (bool, usize) {
    w.session
        .as_ref()
        .unwrap()
        .mcu
        .with_pins(|p| (p.edge_log_enabled(), p.take_edges().len()))
}

#[test]
fn edge_log_is_released_when_the_timed_circuit_is_replaced() {
    let mut w = worker(servo_spec(), "millis_pwm", &[]);
    run_cpu_until(&mut w, 0.05);
    assert!(log_state(&w).0, "servo circuit logs edges");
    w.handle(Command::SetCircuit {
        spec: Box::new(pwm_spec()),
        extra: vec![],
    });
    assert!(!log_state(&w).0, "edge log must be off after the drop");
    // A PWM sketch for 0.3 s (4.8M cycles, ~300 pin edges) must not accumulate anything.
    run_cpu_until(&mut w, 0.35);
    assert_eq!(log_state(&w), (false, 0));
}

#[test]
fn edge_log_stays_on_and_drained_with_a_scope_after_the_swap() {
    let mut w = worker(servo_spec(), "millis_pwm", &[("d9", bp("D9"))]);
    run_until(&mut w, 0.05);
    w.handle(Command::SetCircuit {
        spec: Box::new(pwm_spec()),
        extra: vec![],
    });
    run_until(&mut w, 0.35);
    let (on, pending) = log_state(&w);
    assert!(on, "the scope needs the log");
    assert!(
        pending < 20,
        "the scope drains the log every chunk: {pending}"
    );
}
