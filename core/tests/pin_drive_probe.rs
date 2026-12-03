//! A probe on a net touched by nothing but an MCU pin reads what the pin drives (unloaded), and
//! the USART transmitter drives its TX pin with exact bit timing.
use pinboard_core::board::Board;
use pinboard_core::circuit::component_loader::ComponentLibrary;
use pinboard_core::circuit::{
    BreadboardPreset, BreadboardSpec, Circuit, CircuitSpec, Hole, Node, PlacedComponent, Wire,
};
use pinboard_core::cpu::{Cpu, McuConfig};
use pinboard_core::mcu::regmap_atmega2560 as m2560;
use pinboard_core::mcu::regmap_atmega328p as m328;
use pinboard_core::mcu::usart::{Usart, UsartVariant};
use pinboard_core::mcu::{Mcu, PinBus};

const TXEN: u8 = 1 << 3;
const RXEN: u8 = 1 << 4;

fn bp(n: &str) -> Node {
    Node::BoardPin(n.into())
}
fn hole(c: char, r: u32) -> Node {
    Node::Hole {
        breadboard: 0,
        hole: Hole::strip(c, r),
    }
}
fn spec(wires: Vec<Wire>, components: Vec<PlacedComponent>) -> CircuitSpec {
    CircuitSpec {
        breadboards: vec![BreadboardSpec::new(0, BreadboardPreset::Full)],
        wires,
        components,
    }
}
fn build(spec: &CircuitSpec) -> Circuit {
    let root = env!("CARGO_MANIFEST_DIR");
    let board = Board::load(format!("{root}/../boards/uno/board.toml")).unwrap();
    let lib = ComponentLibrary::scan(format!("{root}/../components")).unwrap();
    Circuit::build(&board, &lib, spec).unwrap()
}
/// Solve with D13 in the given state and read `node`.
fn probe(sp: &CircuitSpec, node: &Node, output: bool, level: bool, pullup: bool) -> Option<f64> {
    let mut c = build(sp);
    let mut pins = PinBus::new(70);
    pins.set_mcu(13, output, level, pullup);
    c.update(&mut pins).unwrap();
    c.voltage(c.state().unwrap(), node)
}
fn near(v: Option<f64>, want: f64, tol: f64) {
    let v = v.expect("net should read a level, got open");
    assert!((v - want).abs() < tol, "{v} V, want {want} V");
}

#[test]
fn bare_pin_reads_its_driven_level() {
    // Board only: nothing attached to D13.
    let c = spec(vec![], vec![]);
    near(probe(&c, &bp("D13"), true, true, false), 5.0, 1e-12);
    near(probe(&c, &bp("D13"), true, false, false), 0.0, 1e-12);
    // High-Z input floating is open; input with pull-up reads VCC (unloaded pull-up).
    assert_eq!(probe(&c, &bp("D13"), false, false, false), None);
    near(probe(&c, &bp("D13"), false, true, true), 5.0, 1e-12);
}

#[test]
fn wire_only_net_and_multimeter_pair() {
    // D13 -> wire -> hole, nothing else on the strip: the whole net reads the pin level.
    let c = spec(
        vec![Wire {
            a: bp("D13"),
            b: hole('a', 5),
        }],
        vec![],
    );
    near(probe(&c, &hole('c', 5), true, true, false), 5.0, 1e-12);
    // A multimeter pair across D13 and GND: V(D13) - V(GND).
    let v13 = probe(&c, &bp("D13"), true, true, false).unwrap();
    let gnd = probe(&c, &bp("GND"), true, true, false).unwrap();
    assert!((v13 - gnd - 5.0).abs() < 1e-12);
    // Another strip stays open.
    assert_eq!(probe(&c, &hole('c', 9), true, true, false), None);
}

#[test]
fn loaded_pin_numbers_are_unchanged() {
    // D13 -> LED -> 220 -> GND: the 25 ohm output resistance still shows under load.
    let c = spec(
        vec![
            Wire {
                a: bp("D13"),
                b: hole('a', 10),
            },
            Wire {
                a: bp("GND"),
                b: hole('a', 14),
            },
        ],
        vec![
            PlacedComponent {
                id: "led1".into(),
                component: "led".into(),
                holes: vec![(0, Hole::strip('b', 10)), (0, Hole::strip('b', 13))],
            },
            PlacedComponent {
                id: "r1".into(),
                component: "resistor".into(),
                holes: vec![(0, Hole::strip('c', 13)), (0, Hole::strip('c', 14))],
            },
        ],
    );
    let pin = probe(&c, &bp("D13"), true, true, false).unwrap();
    let mid = probe(&c, &hole('a', 13), true, true, false).unwrap();
    assert!((pin - 4.70).abs() < 0.01, "pin {pin}");
    assert!((mid - 2.68).abs() < 0.01, "mid {mid}");
}

#[test]
fn alt_drive_reads_on_a_bare_pin_and_rx_stays_open() {
    let mut c = build(&spec(vec![], vec![]));
    let mut pins = PinBus::new(70);
    pins.set_alt_drive(1, Some(false), 0);
    c.update(&mut pins).unwrap();
    near(c.voltage(c.state().unwrap(), &bp("D1")), 0.0, 1e-12);
    assert_eq!(c.voltage(c.state().unwrap(), &bp("D0")), None);
}

// ---- USART TX pin ----

struct Rig {
    mcu: Mcu,
    pin: u8,
    ctrl_b: u16,
    ubrr: u16,
    ctrl_a: u16,
    ctrl_c: u16,
    udr: u16,
}

fn uno() -> Rig {
    let (u, _) = Usart::new_with_handle(0, UsartVariant::Atmega328p);
    let mut cpu = Cpu::from_config(McuConfig::atmega328p());
    cpu.load_flash(&[0xFF, 0xCF]).unwrap(); // rjmp .-2
    cpu.set_sp(0x8FF);
    let mcu = Mcu::new(cpu, vec![Box::new(u)]).unwrap();
    mcu.with_pins(|p| p.set_edge_log(true));
    Rig {
        mcu,
        pin: 1,
        ctrl_b: m328::UCSR0B,
        ubrr: m328::UBRR0L,
        ctrl_a: m328::UCSR0A,
        ctrl_c: m328::UCSR0C,
        udr: m328::UDR0,
    }
}

fn mega_usart1() -> Rig {
    let (u, _) = Usart::new_with_handle(1, UsartVariant::Atmega2560);
    let mut cpu = Cpu::from_config(McuConfig::atmega2560());
    cpu.load_flash(&[0xFF, 0xCF]).unwrap();
    cpu.set_sp(0x21FF);
    let mcu = Mcu::new(cpu, vec![Box::new(u)]).unwrap();
    mcu.with_pins(|p| p.set_edge_log(true));
    Rig {
        mcu,
        pin: 18,
        ctrl_b: m2560::UCSR1B,
        ubrr: m2560::UBRR1L,
        ctrl_a: m2560::UCSR1A,
        ctrl_c: m2560::UCSR1C,
        udr: m2560::UDR1,
    }
}

/// Levels of `pin` as (bus clock, driven level) from the edge log.
fn edges(m: &Mcu, pin: u8) -> Vec<(u64, bool)> {
    m.with_pins(|p| p.take_edges())
        .into_iter()
        .filter(|e| e.pin == pin)
        .map(|e| (e.at, e.state.alt_drive.expect("TX driven")))
        .collect()
}

/// Edges a frame of `bits` (start..stop, LSB first) starting at `t0` must show, given the level
/// before it.
fn expected(t0: u64, bit_cycles: u64, bits: &[bool], mut prev: bool) -> Vec<(u64, bool)> {
    let mut out = Vec::new();
    for (i, &b) in bits.iter().enumerate() {
        if b != prev {
            out.push((t0 + i as u64 * bit_cycles, b));
            prev = b;
        }
    }
    out
}

fn frame_bits(byte: u8) -> Vec<bool> {
    let mut v = vec![false];
    v.extend((0..8).map(|i| byte >> i & 1 == 1));
    v.push(true);
    v
}

/// Send `bytes` back to back (UDR double buffer) with the given UBRR / U2X; `batched` runs with
/// `run_cycles`, else one `step` at a time. Returns the edges and the bit time in cycles.
fn send(r: &mut Rig, bytes: &[u8], ubrr: u8, u2x: bool, batched: bool) -> (Vec<(u64, bool)>, u64) {
    let m = &mut r.mcu;
    m.cpu.write_data(r.ubrr, ubrr);
    m.cpu.write_data(r.ctrl_a, if u2x { 2 } else { 0 });
    m.cpu.write_data(r.ctrl_b, TXEN);
    let bit = (u64::from(ubrr) + 1) * if u2x { 8 } else { 16 };
    let mut all = edges(m, r.pin);
    m.cpu.write_data(r.udr, bytes[0]);
    m.step().unwrap();
    for &b in &bytes[1..] {
        m.cpu.write_data(r.udr, b);
    }
    let total = bit * 10 * bytes.len() as u64 + 40;
    if batched {
        m.run_cycles(total).unwrap();
    } else {
        let end = m.cpu.cycles + total;
        while m.cpu.cycles < end {
            m.step().unwrap();
        }
    }
    all.extend(edges(m, r.pin));
    (all, bit)
}

fn check_bytes(r: &mut Rig, bytes: &[u8], ubrr: u8, u2x: bool, batched: bool) {
    let (got, bit) = send(r, bytes, ubrr, u2x, batched);
    assert_eq!(got[0], (0, true), "idle high at TXEN");
    let mut want = vec![(0, true)];
    for (k, &b) in bytes.iter().enumerate() {
        want.extend(expected(k as u64 * bit * 10, bit, &frame_bits(b), true));
    }
    assert_eq!(got, want, "bit edges at ubrr {ubrr} u2x {u2x}");
}

#[test]
fn tx_pin_9600_u_and_a_back_to_back() {
    for batched in [true, false] {
        let mut r = uno();
        check_bytes(&mut r, b"UA", 103, false, batched);
    }
    // Bit time is 104 * 16 cycles = 104.0 us at 16 MHz (104.17 us nominal): within 0.5 %.
    assert!(((104.0 - 104.17f64) / 104.17).abs() < 0.005);
}

#[test]
fn tx_pin_115200_variants_use_the_programmed_ubrr() {
    // U2X=0, UBRR=8: 144 cycles (9 us); U2X=1, UBRR=16: 136 cycles (8.5 us).
    for (ubrr, u2x) in [(8u8, false), (16, true)] {
        for batched in [true, false] {
            let mut r = uno();
            check_bytes(&mut r, b"UA", ubrr, u2x, batched);
            let mut r = uno();
            check_bytes(&mut r, b"\x00\xFF", ubrr, u2x, batched);
        }
    }
}

#[test]
fn tx_pin_mega_usart1_on_pin_18() {
    let mut r = mega_usart1();
    check_bytes(&mut r, b"UA", 103, false, true);
    // Pin 1 (USART0 TX) was never touched.
    assert!(r.mcu.with_pins(|p| p.driven_level(1)).is_none());
}

#[test]
fn tx_pin_released_when_disabled_and_rx_pin_untouched() {
    let mut r = uno();
    r.mcu.cpu.write_data(r.ctrl_b, TXEN | RXEN);
    assert_eq!(r.mcu.with_pins(|p| p.driven_level(1)), Some(true));
    assert_eq!(
        r.mcu.with_pins(|p| p.driven_level(0)),
        None,
        "RX stays input"
    );
    r.mcu.cpu.write_data(r.ctrl_b, RXEN);
    assert_eq!(r.mcu.with_pins(|p| p.driven_level(1)), None);
}

#[test]
fn serial_monitor_bytes_and_timing_are_unchanged() {
    // The host side (TxFrame bytes + end cycles) is the same with the pin logged or not.
    let run = |log: bool| {
        let (u, h) = Usart::new_with_handle(0, UsartVariant::Atmega328p);
        let mut cpu = Cpu::from_config(McuConfig::atmega328p());
        cpu.load_flash(&[0xFF, 0xCF]).unwrap();
        cpu.set_sp(0x8FF);
        let mut m = Mcu::new(cpu, vec![Box::new(u)]).unwrap();
        m.with_pins(|p| p.set_edge_log(log));
        m.cpu.write_data(m328::UBRR0L, 103);
        m.cpu.write_data(m328::UCSR0B, TXEN);
        m.cpu.write_data(m328::UDR0, b'U');
        m.step().unwrap();
        m.cpu.write_data(m328::UDR0, b'A');
        m.run_cycles(2 * 16640 + 10).unwrap();
        h.take_tx_frames()
    };
    let a = run(false);
    assert_eq!(a, run(true));
    assert_eq!(a.iter().map(|f| f.data as u8).collect::<Vec<_>>(), b"UA");
    assert_eq!((a[0].cycle, a[1].cycle), (16640, 2 * 16640));
}

// ---- UMSEL (synchronous / SPI-master modes do not drive TXD as async TX) ----

#[test]
fn tx_pin_not_driven_in_sync_or_spi_master_mode() {
    for umsel in [0x00u8, 0x40, 0x80, 0xC0] {
        let want = (umsel == 0).then_some(true);
        // Uno, then Mega USART0..3 (TX pins 1, 18, 16, 14).
        let mut rigs = vec![(uno(), m328::UCSR0B, m328::UCSR0C)];
        let mega = [
            (1u8, m2560::UCSR0B, m2560::UCSR0C),
            (18, m2560::UCSR1B, m2560::UCSR1C),
            (16, m2560::UCSR2B, m2560::UCSR2C),
            (14, m2560::UCSR3B, m2560::UCSR3C),
        ];
        for (i, (pin, b, c)) in mega.into_iter().enumerate() {
            let (u, _) = Usart::new_with_handle(i as u8, UsartVariant::Atmega2560);
            let mut cpu = Cpu::from_config(McuConfig::atmega2560());
            cpu.load_flash(&[0xFF, 0xCF]).unwrap();
            cpu.set_sp(0x21FF);
            let mcu = Mcu::new(cpu, vec![Box::new(u)]).unwrap();
            let r = Rig {
                mcu,
                pin,
                ctrl_b: b,
                ubrr: 0,
                ctrl_a: 0,
                ctrl_c: c,
                udr: 0,
            };
            rigs.push((r, b, c));
        }
        for (mut r, b, c) in rigs {
            let pin = r.pin;
            let level = |r: &Rig| r.mcu.with_pins(|p| p.driven_level(pin));
            // TXEN first, then UMSEL.
            r.mcu.cpu.write_data(b, TXEN);
            r.mcu.cpu.write_data(c, umsel | 0x06);
            assert_eq!(level(&r), want, "pin {pin} umsel {umsel:#x}");
            // UMSEL first, then TXEN.
            r.mcu.cpu.write_data(b, 0);
            r.mcu.cpu.write_data(c, umsel | 0x06);
            assert_eq!(level(&r), None);
            r.mcu.cpu.write_data(b, TXEN);
            assert_eq!(level(&r), want, "pin {pin} umsel {umsel:#x}");
            // Back to async: the transmitter owns the pin again.
            r.mcu.cpu.write_data(c, 0x06);
            assert_eq!(level(&r), Some(true));
        }
    }
}

// ---- frame formats, decoded independently of the implementation ----

#[derive(Clone, Copy)]
enum Par {
    None,
    Even,
    Odd,
}

#[derive(Clone, Copy)]
struct Fmt {
    name: &'static str,
    nbits: usize,
    par: Par,
    stops: usize,
}

impl Fmt {
    /// (UCSRnC, UCSRnB bits besides TXEN) per the datasheet: UCSZ1:0 (bits 2:1) = 00/01/10/11
    /// for 5/6/7/8 bits, UCSZ2 (UCSRnB bit 2) with UCSZ=11 for 9; UPM1:0 (bits 5:4) = 10 even,
    /// 11 odd; USBS is bit 3.
    fn regs(&self) -> (u8, u8) {
        let (ucsz, b) = match self.nbits {
            5 => (0u8, 0u8),
            6 => (1, 0),
            7 => (2, 0),
            8 => (3, 0),
            _ => (3, 4),
        };
        let upm = match self.par {
            Par::None => 0u8,
            Par::Even => 2,
            Par::Odd => 3,
        };
        (ucsz << 1 | upm << 4 | u8::from(self.stops == 2) << 3, b)
    }
    fn frame_len(&self) -> usize {
        1 + self.nbits + usize::from(!matches!(self.par, Par::None)) + self.stops
    }
    /// Line levels for one frame, built bit by bit (no shared code with the USART).
    fn oracle_bits(&self, word: u16) -> Vec<bool> {
        let mut v = vec![false];
        let mut x = false;
        for i in 0..self.nbits {
            let b = word >> i & 1 == 1;
            x ^= b;
            v.push(b);
        }
        match self.par {
            Par::None => {}
            Par::Even => v.push(x),
            Par::Odd => v.push(!x),
        }
        v.extend(std::iter::repeat_n(true, self.stops));
        v
    }
    /// Decode one frame from a line sampled mid-bit; asserts start, parity and stop levels.
    fn decode(&self, level_at: &dyn Fn(u64) -> bool, t0: u64, bit: u64) -> u16 {
        let s = |k: usize| level_at(t0 + k as u64 * bit + bit / 2);
        assert!(!s(0), "{}: start bit low", self.name);
        let mut word = 0u16;
        let mut ones = 0u32;
        for i in 0..self.nbits {
            if s(1 + i) {
                word |= 1 << i;
                ones += 1;
            }
        }
        let mut k = 1 + self.nbits;
        match self.par {
            Par::None => {}
            Par::Even => {
                assert_eq!(
                    s(k),
                    !ones.is_multiple_of(2),
                    "{}: even parity bit",
                    self.name
                );
                k += 1;
            }
            Par::Odd => {
                assert_eq!(
                    s(k),
                    ones.is_multiple_of(2),
                    "{}: odd parity bit",
                    self.name
                );
                k += 1;
            }
        }
        for j in 0..self.stops {
            assert!(s(k + j), "{}: stop bit {j} high", self.name);
        }
        word
    }
}

const fn fmt(name: &'static str, nbits: usize, par: Par, stops: usize) -> Fmt {
    Fmt {
        name,
        nbits,
        par,
        stops,
    }
}

const FORMATS: [Fmt; 7] = [
    fmt("8N1", 8, Par::None, 1),
    fmt("8E2", 8, Par::Even, 2),
    fmt("8O1", 8, Par::Odd, 1),
    fmt("7O1", 7, Par::Odd, 1),
    fmt("5N1", 5, Par::None, 1),
    fmt("9N1", 9, Par::None, 1),
    fmt("6E1", 6, Par::Even, 1),
];

/// Send `words` back to back in format `f` (bit 8 of a word goes through TXB8) and return the
/// logged edges.
fn send_fmt(
    r: &mut Rig,
    f: &Fmt,
    words: &[u16],
    ubrr: u8,
    u2x: bool,
    batched: bool,
) -> Vec<(u64, bool)> {
    let (c, b_extra) = f.regs();
    let m = &mut r.mcu;
    m.cpu.write_data(r.ubrr, ubrr);
    m.cpu.write_data(r.ctrl_a, if u2x { 2 } else { 0 });
    m.cpu.write_data(r.ctrl_c, c);
    let ctrl_b = |w: u16| TXEN | b_extra | u8::from(w >> 8 & 1 == 1);
    m.cpu.write_data(r.ctrl_b, ctrl_b(words[0]));
    let bit = (u64::from(ubrr) + 1) * if u2x { 8 } else { 16 };
    let mut all = edges(m, r.pin);
    m.cpu.write_data(r.udr, words[0] as u8);
    m.step().unwrap();
    for &w in &words[1..] {
        m.cpu.write_data(r.ctrl_b, ctrl_b(w));
        m.cpu.write_data(r.udr, w as u8);
    }
    let total = bit * f.frame_len() as u64 * words.len() as u64 + 40;
    if batched {
        m.run_cycles(total).unwrap();
    } else {
        let end = m.cpu.cycles + total;
        while m.cpu.cycles < end {
            m.step().unwrap();
        }
    }
    all.extend(edges(m, r.pin));
    all
}

/// `jmp 0`: a 3-cycle loop, so instruction ends fall off the edge grid.
const JMP_LOOP: [u8; 4] = [0x0C, 0x94, 0x00, 0x00];

fn check_fmt(f: &Fmt, pair: [u16; 2], ubrr: u8, u2x: bool, jmp_loop: bool, batched: bool) {
    let mask = (1u16 << f.nbits) - 1;
    // UDR is double buffered: two words back to back per run.
    let words = pair.map(|w| w & mask);
    let mut r = uno();
    if jmp_loop {
        r.mcu.cpu.load_flash(&JMP_LOOP).unwrap();
    }
    let got = send_fmt(&mut r, f, &words, ubrr, u2x, batched);
    let bit = (u64::from(ubrr) + 1) * if u2x { 8 } else { 16 };
    let flen = f.frame_len() as u64 * bit;
    let mut want = vec![(0, true)];
    for (k, &w) in words.iter().enumerate() {
        want.extend(expected(k as u64 * flen, bit, &f.oracle_bits(w), true));
    }
    let ctx = format!(
        "{} ubrr {ubrr} u2x {u2x} jmp {jmp_loop} batched {batched}",
        f.name
    );
    assert_eq!(got, want, "edges {ctx}");
    // Independent decode of the logged line.
    let level_at = |t: u64| got.iter().rev().find(|e| e.0 <= t).is_none_or(|e| e.1);
    for (k, &w) in words.iter().enumerate() {
        assert_eq!(
            f.decode(&level_at, k as u64 * flen, bit),
            w,
            "decoded {ctx}"
        );
    }
}

#[test]
fn tx_pin_frame_formats_decode_bit_exact() {
    for f in &FORMATS {
        for (ubrr, u2x) in [(103u8, false), (103, true), (3, false), (16, true)] {
            for jmp_loop in [false, true] {
                for batched in [true, false] {
                    for pair in [
                        [0x1A5, 0x0FF],
                        [0x000, 0x155],
                        [0x07C, 0x0AA],
                        [0x1FF, 0x001],
                    ] {
                        check_fmt(f, pair, ubrr, u2x, jmp_loop, batched);
                    }
                }
            }
        }
    }
}

#[test]
fn tx_pin_edges_are_backdated_when_a_lump_overshoots_the_edge() {
    // `Mcu::run_cycles` ends a lump at the first instruction boundary at or after the next
    // edge (lumps are cut at every edge, so one tick never spans a whole bit). With a 3-cycle
    // loop that boundary lands 1-2 cycles after most edges, so each edge must be stamped back
    // by the overshoot to match the absolute oracle; stamping at the end of the lump
    // (back = 0) fails here and in the formats test.
    let mut r = uno();
    r.mcu.cpu.load_flash(&JMP_LOOP).unwrap();
    let (got, bit) = send(&mut r, b"U\xA5", 3, false, true);
    assert_eq!(bit, 64);
    let mut want = vec![(0, true)];
    for (k, &b) in b"U\xA5".iter().enumerate() {
        want.extend(expected(k as u64 * 640, bit, &frame_bits(b), true));
    }
    assert_eq!(got, want);
}

#[test]
fn tx_pin_edges_exact_when_one_tick_spans_many_bits() {
    // Drive the peripheral directly with one lump of 2 bytes x 10 bits x 64 cycles (250000
    // baud): far larger than a bit time. Every edge must still be stamped at its own cycle,
    // identical to ticking one cycle (or an odd number of cycles) at a time.
    use pinboard_core::mcu::{Ctx, IrqController, Peripheral};
    let run = |lump: u64| -> Vec<(u64, bool)> {
        let (mut u, _) = Usart::new_with_handle(0, UsartVariant::Atmega328p);
        let mut pins = PinBus::new(32);
        pins.set_edge_log(true);
        let mut irq = IrqController::new();
        let tick = |u: &mut Usart, pins: &mut PinBus, irq: &mut IrqController, n: u64| {
            pins.advance(n);
            u.tick(n as u32, &mut Ctx { irq, pins });
        };
        {
            let mut ctx = Ctx {
                irq: &mut irq,
                pins: &mut pins,
            };
            u.write(m328::UBRR0L, 3, 0, &mut ctx);
            u.write(m328::UCSR0B, TXEN, 0, &mut ctx);
            u.write(m328::UDR0, 0x55, 0, &mut ctx);
        }
        tick(&mut u, &mut pins, &mut irq, 1);
        {
            let mut ctx = Ctx {
                irq: &mut irq,
                pins: &mut pins,
            };
            u.write(m328::UDR0, 0xC3, 0, &mut ctx);
        }
        let mut left = 1900 - 1;
        while left > 0 {
            let n = lump.min(left);
            tick(&mut u, &mut pins, &mut irq, n);
            left -= n;
        }
        pins.take_edges()
            .into_iter()
            .filter(|e| e.pin == 1)
            .map(|e| (e.at, e.state.alt_drive.expect("driven")))
            .collect()
    };
    let mut want = vec![(0, true)];
    for (k, &b) in [0x55u8, 0xC3].iter().enumerate() {
        want.extend(expected(k as u64 * 640, 64, &frame_bits(b), true));
    }
    assert_eq!(run(1900), want, "one big lump");
    assert_eq!(run(1), want, "single cycles");
    assert_eq!(run(37), want, "odd lumps");
}
