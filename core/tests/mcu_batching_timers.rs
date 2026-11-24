//! `Mcu::run_cycles` must equal stepping with `Mcu::step` for timer-heavy programs.
//!
//! Part 1: hand-encoded Timer1 programs (both boards) and Timer3/4/5 programs (Mega) covering
//! overflow and compare-match interrupts, fast/phase-correct/CTC modes, several prescalers,
//! OC pin output and input capture. There is no assembler in core, so opcodes are encoded here
//! (checked against the AVR Instruction Set Manual); see `cpu_bit_mcu.rs` for the same style.
//!
//! Part 2: a seeded random-program fuzz over timers, USARTs, ADC, ports and SPI, with random
//! chunk sizes and external injections between chunks. `PINBOARD_FUZZ_SEEDS` raises the seed
//! count (default 60 per board, 100k cycles each).
use pinboard_core::board::Board;
use pinboard_core::mcu::assemble::{mcu_for_board, McuHandles, McuOptions};
use pinboard_core::mcu::{Mcu, PinEvent, PIN_COUNT};

const UNO: &str = "uno";
const MEGA: &str = "mega2560";

// ---------------------------------------------------------------------------------------------
// Encoders (word values from the AVR Instruction Set Manual).

const NOP: u16 = 0x0000;
const SEI: u16 = 0x9478;
const CLI: u16 = 0x94F8;
const RETI: u16 = 0x9518;
const SLEEP: u16 = 0x9588;
const WDR: u16 = 0x95A8;

fn ldi(d: u8, k: u8) -> u16 {
    assert!((16..32).contains(&d));
    0xE000 | ((u16::from(k) & 0xF0) << 4) | ((u16::from(d) - 16) << 4) | (u16::from(k) & 0x0F)
}
/// Two-register ALU op (ADD 0x0C00, ADC 0x1C00, SUB 0x1800, AND 0x2000, EOR 0x2400, OR 0x2800,
/// MOV 0x2C00, CP 0x1400, CPC 0x0400, CPSE 0x1000, MUL 0x9C00).
fn alu(base: u16, d: u8, r: u8) -> u16 {
    base | ((u16::from(r) & 0x10) << 5) | (u16::from(d) << 4) | (u16::from(r) & 0x0F)
}
/// One-register op: base | d << 4 (COM 0x9400, INC 0x9403, DEC 0x940A, ...).
fn one(base: u16, d: u8) -> u16 {
    base | (u16::from(d) << 4)
}
/// IN (0xB000) / OUT (0xB800) with I/O address `a` (0..=63).
fn io(base: u16, a: u8, r: u8) -> u16 {
    base | (u16::from(r) << 4) | ((u16::from(a) & 0x30) << 5) | (u16::from(a) & 0x0F)
}
/// SBI (0x9A00), CBI (0x9800), SBIC (0x9900), SBIS (0x9B00): I/O address 0..=31, bit 0..=7.
fn bit_io(base: u16, a: u8, b: u8) -> u16 {
    base | (u16::from(a) << 3) | u16::from(b)
}
/// SBRC (0xFC00) / SBRS (0xFE00).
fn sbr(base: u16, r: u8, b: u8) -> u16 {
    base | (u16::from(r) << 4) | u16::from(b)
}
fn sts(k: u16, r: u8) -> [u16; 2] {
    [0x9200 | (u16::from(r) << 4), k]
}
fn lds(r: u8, k: u16) -> [u16; 2] {
    [0x9000 | (u16::from(r) << 4), k]
}
/// BRBC s, k (BRNE is BRBC 1).
fn brbc(s: u16, k: i16) -> u16 {
    0xF400 | ((k as u16 & 0x7F) << 3) | s
}
fn rjmp(k: i16) -> u16 {
    0xC000 | (k as u16 & 0x0FFF)
}
/// SBIW d (d in 24, 26, 28, 30), constant 0..=63.
fn sbiw(d: u8, k: u8) -> u16 {
    0x9700 | ((u16::from(k) & 0x30) << 2) | (((u16::from(d) - 24) / 2) << 4) | (u16::from(k) & 0x0F)
}
fn movw(d: u8, r: u8) -> u16 {
    0x0100 | ((u16::from(d) / 2) << 4) | (u16::from(r) / 2)
}
/// BSET s (0x9408) / BCLR s (0x9488).
fn bset(s: u16) -> u16 {
    0x9408 | (s << 4)
}
fn bclr(s: u16) -> u16 {
    0x9488 | (s << 4)
}
/// BST (0xFA00) / BLD (0xF800) on register d, bit b.
fn bst_bld(base: u16, d: u8, b: u8) -> u16 {
    base | (u16::from(d) << 4) | u16::from(b)
}

/// Instruction words under construction; branch targets are word indices within `self.0`.
#[derive(Default)]
struct Code(Vec<u16>);

impl Code {
    fn w(&mut self, op: u16) {
        self.0.push(op);
    }
    fn w2(&mut self, op: [u16; 2]) {
        self.0.extend(op);
    }
    fn pos(&self) -> usize {
        self.0.len()
    }
    /// LDI r16, v; STS addr, r16.
    fn set(&mut self, addr: u16, v: u8) {
        self.w(ldi(16, v));
        self.w2(sts(addr, 16));
    }
    /// 16-bit register, high byte first (the TEMP protocol for TCNT, ICR and OCR).
    fn set16(&mut self, addr: u16, v: u16) {
        self.set(addr + 1, (v >> 8) as u8);
        self.set(addr, v as u8);
    }
    fn rjmp_to(&mut self, target: usize) {
        let k = target as i32 - (self.pos() as i32 + 1);
        self.w(rjmp(k as i16));
    }
    fn brne_to(&mut self, target: usize) {
        let k = target as i32 - (self.pos() as i32 + 1);
        self.w(brbc(1, k as i16));
    }
}

/// Vector table size (words are `2 * n`): 26 vectors on the 328P, 58 on the 2560.
fn vector_count(mega: bool) -> usize {
    if mega {
        58
    } else {
        26
    }
}

/// Flash image: reset jumps past the table, every vector is RETI, `isrs` override vectors
/// (each body is at most two words), `main` runs after the table.
fn image(mega: bool, main: &[u16], isrs: &[(usize, [u16; 2])]) -> Vec<u8> {
    let nvec = vector_count(mega);
    let mut words = vec![0xFFFFu16; 2 * nvec + main.len()];
    for v in 1..nvec {
        words[2 * v] = RETI;
        words[2 * v + 1] = NOP;
    }
    words[0] = rjmp((2 * nvec - 1) as i16);
    words[1] = NOP;
    for &(v, body) in isrs {
        words[2 * v] = body[0];
        words[2 * v + 1] = body[1];
    }
    words[2 * nvec..].copy_from_slice(main);
    words.iter().flat_map(|w| w.to_le_bytes()).collect()
}

// ---------------------------------------------------------------------------------------------
// Harness: two machines, one stepped and one batched, identical injections, full comparison.

fn machine(board: &str, img: &[u8]) -> (Mcu, McuHandles) {
    let path = format!(
        "{}/../boards/{board}/board.toml",
        env!("CARGO_MANIFEST_DIR")
    );
    let b = Board::load(path).unwrap();
    let (mut mcu, h) = mcu_for_board(&b, McuOptions::default()).unwrap();
    mcu.cpu.load_flash(img).unwrap();
    (mcu, h)
}

/// An external input applied identically to both machines between two chunks.
#[derive(Debug, Clone, PartialEq)]
enum Op {
    Nothing,
    Rx(usize, Vec<u8>),
    Ext(u8, Option<bool>),
    Ovr(u8, Option<bool>),
    Analog(u8, f32),
    Spi(u8),
    Reset,
}

fn apply(op: &Op, mcu: &mut Mcu, h: &McuHandles) {
    match op {
        Op::Nothing => {}
        Op::Rx(u, bytes) => {
            if let Some(u) = h.usarts.get(*u) {
                u.push_rx(bytes);
            }
        }
        Op::Ext(p, l) => mcu.with_pins(|pins| pins.set_external(*p, *l)),
        Op::Ovr(p, l) => mcu.with_pins(|pins| pins.set_override(*p, *l)),
        Op::Analog(p, v) => mcu.with_pins(|pins| pins.set_external_analog(*p, *v)),
        Op::Spi(b) => {
            h.spi.push_slave(*b);
        }
        Op::Reset => mcu.reset(),
    }
}

#[derive(Debug, PartialEq)]
struct Observed {
    cycles: u64,
    pc: u32,
    sp: u16,
    sreg: u8,
    regs: Vec<u8>,
    /// Data space 0x20..0x400: every I/O register, plus SRAM.
    data: Vec<u8>,
    events: Vec<PinEvent>,
    levels: Vec<bool>,
    tx: Vec<(u8, u64)>,
}

fn observe(mcu: &mut Mcu, h: &McuHandles) -> Observed {
    let events = mcu.with_pins(|p| p.drain_events());
    let levels = mcu.with_pins(|p| (0..PIN_COUNT as u8).map(|i| p.read_pin(i)).collect());
    let tx = h
        .usarts
        .iter()
        .flat_map(|u| u.take_tx_frames())
        .map(|f| (f.data as u8, f.cycle))
        .collect();
    let data = (0x20..0x400u16).map(|a| mcu.cpu.read_data(a)).collect();
    Observed {
        cycles: mcu.cpu.cycles,
        pc: mcu.cpu.pc,
        sp: mcu.cpu.sp(),
        sreg: mcu.cpu.sreg(),
        regs: (0..32).map(|r| mcu.cpu.reg(r)).collect(),
        data,
        events,
        levels,
        tx,
    }
}

fn step_cycles(mcu: &mut Mcu, n: u64) {
    let target = mcu.cpu.cycles + n;
    while mcu.cpu.cycles < target {
        mcu.step().unwrap();
    }
}

/// Feed `next` (chunk size, injection) until `total` requested cycles have run. Returns the
/// pin events, serial frames and chunks in which an ISR counter (r20..=r24) changed, so callers
/// can assert the run was not vacuous.
fn run_pair(
    label: &str,
    board: &str,
    img: &[u8],
    total: u64,
    mut next: impl FnMut() -> (u64, Op),
) -> (usize, usize, usize) {
    let (mut a, ha) = machine(board, img);
    let (mut b, hb) = machine(board, img);
    let (mut events, mut frames, mut elapsed, mut chunk) = (0, 0, 0u64, 0usize);
    let mut isr_chunks = 0usize;
    let mut last_isr = vec![0u8; 5];
    while elapsed < total {
        let (n, op) = next();
        chunk += 1;
        elapsed += n;
        apply(&op, &mut a, &ha);
        apply(&op, &mut b, &hb);
        let before = a.cpu.cycles;
        step_cycles(&mut a, n);
        b.run_cycles(n).unwrap();
        let oa = observe(&mut a, &ha);
        if oa.regs[20..25] != last_isr[..] {
            isr_chunks += 1;
            last_isr = oa.regs[20..25].to_vec();
        }
        let ob = observe(&mut b, &hb);
        events += oa.events.len();
        frames += oa.tx.len();
        assert_eq!(
            oa, ob,
            "{label}: diverged in chunk {chunk} (cycle {before} + {n}, after {op:?})"
        );
    }
    (events, frames, isr_chunks)
}

/// Fixed chunk schedule; with `icp`, the input pin is toggled at irregular intervals.
fn scheduled(sched: &'static [u64], icp: Option<u8>) -> impl FnMut() -> (u64, Op) {
    let mut i = 0usize;
    move || {
        i += 1;
        let n = sched[(i - 1) % sched.len()];
        let op = match icp {
            Some(p) => Op::Ext(p, Some((i / (1 + i % 4)).is_multiple_of(2))),
            None => Op::Nothing,
        };
        (n, op)
    }
}

const SCHED_MIXED: &[u64] = &[7, 130, 2000, 33];
const SCHED_BIG: &[u64] = &[20_000, 1, 4999];
const SCHED_ONE: &[u64] = &[1];

// ---------------------------------------------------------------------------------------------
// Part 1: timer fixtures.

const TOIE: u8 = 0x01;
const OCIEA: u8 = 0x02;
const OCIEB: u8 = 0x04;
const OCIEC: u8 = 0x08;
const ICIE: u8 = 0x20;

#[derive(Clone, Copy)]
struct Case {
    wgm: u8,
    /// COM bits for channels A, B, C (0 = disconnected).
    com: [u8; 3],
    /// Clock select 1..=5 (prescalers 1, 8, 64, 256, 1024).
    cs: u8,
    ocr: [u16; 3],
    icr: u16,
    /// TIMSK bits (TOIE, OCIEA/B/C, ICIE).
    mask: u8,
    /// (ICES, ICNC): input capture edge and noise canceler.
    capt: (bool, bool),
    /// Toggle the input capture pin between chunks (needs a timer with an ICP pin).
    icp: bool,
}

const fn case(wgm: u8, com: [u8; 3], cs: u8, ocr: [u16; 3], icr: u16, mask: u8) -> Case {
    Case {
        wgm,
        com,
        cs,
        ocr,
        icr,
        mask,
        capt: (false, false),
        icp: false,
    }
}

const fn with_icp(c: Case, ices: bool, icnc: bool) -> Case {
    Case {
        capt: (ices, icnc),
        icp: true,
        ..c
    }
}

/// Timer1 on both boards (Mega Timer1 has no ICP pin wired, so its capture cases only check
/// that the TCCR1B bits do not change the timing).
const T1_CASES: &[Case] = &[
    // Overflow interrupt, prescalers 1 and 64 (2..=5 come from the cases below). Prescaler 64
    // is the slowest that overflows within the run, since normal mode starts near the top.
    case(0, [0, 0, 0], 1, [0; 3], 0, TOIE),
    case(0, [0, 0, 0], 3, [0; 3], 0, TOIE),
    // CTC: OCR1A top, toggle OC1A, clear OC1B, compare A/B interrupts.
    case(4, [1, 2, 0], 3, [0x40, 0x10, 0], 0, OCIEA | OCIEB),
    case(4, [1, 2, 0], 4, [0x10, 0x20, 0], 0, OCIEA | OCIEB | TOIE),
    case(
        4,
        [1, 2, 3],
        2,
        [0x30, 0x08, 0x60],
        0,
        OCIEA | OCIEB | OCIEC,
    ),
    // CTC with ICR top and input capture on the Uno ICP1 pin.
    with_icp(
        case(12, [1, 0, 0], 1, [0x40, 0, 0], 0x80, OCIEA | ICIE),
        true,
        false,
    ),
    // Fast PWM, 8/9/10 bit.
    case(
        5,
        [2, 3, 2],
        2,
        [0x40, 0x90, 0xC0],
        0,
        TOIE | OCIEA | OCIEB | OCIEC,
    ),
    case(6, [2, 2, 0], 4, [0x100, 0x180, 0], 0, TOIE | OCIEB),
    case(7, [2, 2, 0], 3, [0x100, 0x200, 0], 0, OCIEA | TOIE),
    // Fast PWM with ICR top, input capture (noise canceler on).
    with_icp(
        case(
            14,
            [1, 2, 0],
            3,
            [0x100, 0x200, 0],
            0x300,
            TOIE | OCIEB | ICIE,
        ),
        false,
        true,
    ),
    // Fast PWM with OCR1A top.
    case(15, [1, 2, 0], 5, [0x80, 0x40, 0], 0, OCIEA | OCIEB),
    // Phase-correct, 8/9/10 bit, and the ICR and OCR1A tops.
    case(1, [2, 3, 0], 1, [0x30, 0x70, 0], 0, TOIE | OCIEA | OCIEB),
    case(2, [2, 2, 0], 2, [0x60, 0x90, 0], 0, OCIEB | TOIE),
    case(3, [3, 2, 0], 4, [0x100, 0x200, 0], 0, OCIEA | TOIE),
    with_icp(
        case(10, [2, 2, 0], 5, [0x80, 0x100, 0], 0x200, OCIEB | ICIE),
        true,
        true,
    ),
    case(9, [1, 2, 0], 2, [0x100, 0x40, 0], 0, OCIEA | OCIEB | TOIE),
    // Phase and frequency correct with ICR top; capture with the noise canceler off.
    with_icp(
        case(8, [1, 1, 0], 3, [0x40, 0x80, 0], 0x200, ICIE | OCIEA),
        false,
        false,
    ),
    // Plain input capture, edge both ways, overflow running.
    with_icp(case(0, [0; 3], 2, [0; 3], 0, ICIE | TOIE), false, false),
    // Mega Timer1 has no ICP pin, so the overflow bit keeps this case interrupting there too.
    with_icp(case(0, [0; 3], 1, [0; 3], 0, ICIE | TOIE), true, true),
];

/// Timer3/4/5 on the Mega. Timer4 and Timer5 have input capture pins (49 and 48).
const T345_CASES: &[Case] = &[
    case(
        4,
        [1, 2, 3],
        3,
        [0x40, 0x10, 0x20],
        0,
        OCIEA | OCIEB | OCIEC,
    ),
    case(
        5,
        [2, 3, 2],
        2,
        [0x40, 0x90, 0xC0],
        0,
        TOIE | OCIEA | OCIEB | OCIEC,
    ),
    case(2, [2, 2, 2], 1, [0x60, 0x90, 0x30], 0, OCIEB | TOIE),
    with_icp(
        case(14, [1, 2, 2], 5, [0x100, 0x200, 0x80], 0x300, TOIE | ICIE),
        false,
        true,
    ),
    case(0, [0; 3], 4, [0; 3], 0, TOIE),
];

struct Timer {
    base: u16,
    timsk: u16,
    /// DDR address and mask of the OC pins (outputs).
    ddr: (u16, u8),
    /// Interrupt vectors: capture, compare A, B, C, overflow.
    vectors: [Option<usize>; 5],
    icp: Option<u8>,
    /// 8-bit timer: TCNT at base + 2, OCRA/OCRB at base + 3/4, no ICR or OCRC.
    eight: bool,
}

fn timer_of(mega: bool, t: u8) -> Timer {
    match (mega, t) {
        (false, 0) => Timer {
            base: 0x44,
            timsk: 0x6E,
            ddr: (0x2A, 0x60),
            vectors: [None, Some(14), Some(15), None, Some(16)],
            icp: None,
            eight: true,
        },
        (false, 2) => Timer {
            base: 0xB0,
            timsk: 0x70,
            ddr: (0x24, 0x08),
            vectors: [None, Some(7), Some(8), None, Some(9)],
            icp: None,
            eight: true,
        },
        (false, 1) => Timer {
            base: 0x80,
            timsk: 0x6F,
            ddr: (0x24, 0b110),
            vectors: [Some(10), Some(11), Some(12), None, Some(13)],
            icp: Some(8),
            eight: false,
        },
        (true, 1) => Timer {
            base: 0x80,
            timsk: 0x6F,
            ddr: (0x24, 0xE0),
            vectors: [Some(16), Some(17), Some(18), Some(19), Some(20)],
            icp: None,
            eight: false,
        },
        (true, 3) => Timer {
            base: 0x90,
            timsk: 0x71,
            ddr: (0x2D, 0x38),
            vectors: [Some(31), Some(32), Some(33), Some(34), Some(35)],
            icp: None,
            eight: false,
        },
        (true, 4) => Timer {
            base: 0xA0,
            timsk: 0x72,
            ddr: (0x101, 0x38),
            vectors: [Some(41), Some(42), Some(43), Some(44), Some(45)],
            icp: Some(49),
            eight: false,
        },
        (true, 5) => Timer {
            base: 0x120,
            timsk: 0x73,
            ddr: (0x10A, 0x38),
            vectors: [Some(46), Some(47), Some(48), Some(49), Some(50)],
            icp: Some(48),
            eight: false,
        },
        _ => panic!("no timer {t} on {}", if mega { MEGA } else { UNO }),
    }
}

impl Case {
    fn tccra(&self) -> u8 {
        (self.com[0] << 6) | (self.com[1] << 4) | (self.com[2] << 2) | (self.wgm & 3)
    }
    fn tccrb(&self) -> u8 {
        let (ices, icnc) = self.capt;
        ((self.wgm >> 2) << 3) | self.cs | (u8::from(ices) << 6) | (u8::from(icnc) << 7)
    }
}

/// Timer program: configure the mode, outputs and interrupts, enable interrupts, then read
/// TCNT and ICR and burn a few cycles in a loop forever.
fn timer_program(mega: bool, t: &Timer, c: &Case) -> Vec<u16> {
    let mut p = Code::default();
    p.set(t.ddr.0, t.ddr.1);
    let b = t.base;
    p.set(b, c.tccra());
    p.set(b + 1, c.tccrb());
    if t.eight {
        p.set(b + 3, c.ocr[0] as u8);
        p.set(b + 4, c.ocr[1] as u8);
    } else {
        p.set16(b + 8, c.ocr[0]);
        p.set16(b + 0xA, c.ocr[1]);
        if mega {
            p.set16(b + 0xC, c.ocr[2]);
        }
        p.set16(b + 6, c.icr);
    }
    if c.wgm == 0 {
        // Normal mode: start near the top so the overflow interrupt fires within the run.
        if t.eight {
            p.set(b + 2, 0xF0);
        } else {
            p.set16(b + 4, 0xFF00);
        }
    }
    p.set(t.timsk, c.mask);
    p.w(SEI);
    let top = p.pos();
    // Counters live in r20..=r24 (one per vector source); the loop uses r26/r27 and r25.
    p.w2(lds(26, b + if t.eight { 2 } else { 4 }));
    if !t.eight {
        p.w2(lds(27, b + 6));
    }
    p.w(ldi(25, 5));
    let d = p.pos();
    p.w(one(0x940A, 25)); // DEC r25
    p.brne_to(d);
    p.rjmp_to(top);
    p.0
}

/// One ISR per enabled vector: increment a distinct register (r20 + source index), RETI.
fn timer_isrs(t: &Timer) -> Vec<(usize, [u16; 2])> {
    t.vectors
        .iter()
        .enumerate()
        .filter_map(|(i, v)| v.map(|v| (v, [one(0x9403, 20 + i as u8), RETI])))
        .collect()
}

/// Returns (pin events, chunks with an ISR counter change). Every fixture must run at least
/// one ISR, so a broken interrupt path cannot pass on pin events alone.
fn run_timer_cases(board: &str, timers: &[u8], cases: &[Case], total: u64) -> (usize, usize) {
    let mega = board == MEGA;
    let (mut events, mut isrs) = (0, 0);
    for &t in timers {
        let tc = timer_of(mega, t);
        for (k, c) in cases.iter().enumerate() {
            let img = image(mega, &timer_program(mega, &tc, c), &timer_isrs(&tc));
            let icp = if c.icp { tc.icp } else { None };
            let label = format!("{board} T{t} case {k}");
            let mut isr = 0;
            for sched in [SCHED_MIXED, SCHED_BIG] {
                let (e, _, i) = run_pair(&label, board, &img, total, scheduled(sched, icp));
                events += e;
                isr += i;
            }
            let (e, _, i) = run_pair(&label, board, &img, total / 20, scheduled(SCHED_ONE, icp));
            events += e;
            isr += i;
            assert!(isr > 0, "{label}: no ISR ran");
            isrs += isr;
        }
    }
    (events, isrs)
}

#[test]
fn timer1_uno_matches_stepping() {
    let (events, isrs) = run_timer_cases(UNO, &[1], T1_CASES, 200_000);
    assert!(events > 1_000, "timer1 produced {events} pin events");
    assert!(isrs > 0, "timer1 ran no ISR");
}

#[test]
fn timer1_mega_matches_stepping() {
    let (events, isrs) = run_timer_cases(MEGA, &[1], T1_CASES, 200_000);
    assert!(events > 1_000, "timer1 produced {events} pin events");
    assert!(isrs > 0, "timer1 ran no ISR");
}

#[test]
fn timer345_mega_matches_stepping() {
    let (events, isrs) = run_timer_cases(MEGA, &[3, 4, 5], T345_CASES, 200_000);
    assert!(events > 1_000, "timer3/4/5 produced {events} pin events");
    assert!(isrs > 0, "timer3/4/5 ran no ISR");
}

/// 8-bit Timer0 (drives millis) and Timer2 on the Uno: overflow and compare interrupts,
/// normal, CTC, fast PWM and phase-correct modes, several prescalers.
const T08_CASES: &[Case] = &[
    case(0, [0, 0, 0], 2, [0; 3], 0, TOIE),
    case(2, [1, 2, 0], 3, [0x40, 0x10, 0], 0, OCIEA | OCIEB),
    case(3, [2, 3, 0], 1, [0x80, 0x40, 0], 0, TOIE | OCIEA | OCIEB),
    case(1, [2, 2, 0], 4, [0x30, 0x60, 0], 0, OCIEA | TOIE),
    case(7, [2, 2, 0], 2, [0x90, 0x50, 0], 0, OCIEB | TOIE),
];

#[test]
fn timer02_uno_matches_stepping() {
    let (events, isrs) = run_timer_cases(UNO, &[0, 2], T08_CASES, 200_000);
    assert!(events > 0, "timer0/2 produced no pin events");
    assert!(isrs > 0, "timer0/2 ran no ISR");
}

// ---------------------------------------------------------------------------------------------
// Part 2: seeded random programs.

/// splitmix64: small, deterministic, no dependency.
struct Rng(u64);

impl Rng {
    fn word(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn below(&mut self, n: u64) -> u64 {
        self.word() % n
    }
    fn reg(&mut self) -> u8 {
        self.below(32) as u8
    }
    fn hreg(&mut self) -> u8 {
        16 + self.below(16) as u8
    }
    fn pick<T: Copy>(&mut self, xs: &[T]) -> T {
        xs[self.below(xs.len() as u64) as usize]
    }
    /// True with probability `per_mille / 1000`.
    fn chance(&mut self, per_mille: u64) -> bool {
        self.below(1000) < per_mille
    }
}

const ALU_OPS: [u16; 10] = [
    0x0C00, 0x1C00, 0x1800, 0x0800, 0x2000, 0x2400, 0x2800, 0x2C00, 0x1400, 0x0400,
];
const UNARY_OPS: [u16; 8] = [
    0x9400, 0x9401, 0x9402, 0x9403, 0x9405, 0x9406, 0x9407, 0x940A,
];

/// Data addresses worth hitting: timers, USARTs, ADC, SPI, ports (on both boards; the ones
/// a board does not have are SRAM and still must match).
fn interesting() -> Vec<u16> {
    let mut v: Vec<u16> = Vec::new();
    v.extend(0x44..=0x48u16);
    v.extend([0x6E, 0x35]);
    v.extend(0x80..=0x8Cu16);
    v.extend([0x6F, 0x36]);
    v.extend(0xB0..=0xB4u16);
    v.extend([0x70, 0x37]);
    v.extend(0x90..=0x9Cu16);
    v.extend([0x71, 0x38]);
    v.extend(0xA0..=0xACu16);
    v.extend([0x72, 0x39]);
    v.extend(0x120..=0x12Cu16);
    v.extend([0x73, 0x3A]);
    v.extend(0xC0..=0xC6u16);
    v.extend(0xC8..=0xCEu16);
    v.extend(0xD0..=0xD6u16);
    v.extend(0x130..=0x136u16);
    v.extend(0x78..=0x7Fu16);
    v.extend(0x4C..=0x4Eu16);
    v.extend(0x23..=0x2Bu16);
    v.extend(0x100..=0x10Bu16);
    v
}

/// Data address for LDS/STS: mostly from `pool`, otherwise anywhere in 0x60..0x300 (I/O
/// registers above 0x5F and SRAM; SP and SREG are excluded so the stack stays valid).
fn data_addr(rng: &mut Rng, pool: &[u16]) -> u16 {
    if rng.chance(800) {
        rng.pick(pool)
    } else {
        0x60 + rng.below(0x2A0) as u16
    }
}

/// One instruction that never skips or branches (a skip target).
fn simple_op(rng: &mut Rng) -> u16 {
    if rng.chance(500) {
        alu(rng.pick(&ALU_OPS), rng.reg(), rng.reg())
    } else {
        ldi(rng.hreg(), rng.below(256) as u8)
    }
}

/// Emit one self-contained unit: a single instruction, a skip with its one-word target, or a
/// delay loop. Units never branch into each other, so the program is always well formed.
fn emit(rng: &mut Rng, c: &mut Code, env: &Env) {
    let pool = &env.pool;
    match rng.below(100) {
        0..=9 => c.w(ldi(rng.hreg(), rng.below(256) as u8)),
        10..=21 => c.w(alu(rng.pick(&ALU_OPS), rng.reg(), rng.reg())),
        22..=29 => c.w(one(rng.pick(&UNARY_OPS), rng.reg())),
        30..=31 => c.w(alu(0x9C00, rng.reg(), rng.reg())), // MUL
        32..=33 => c.w(movw(2 * rng.below(16) as u8, 2 * rng.below(16) as u8)),
        34..=35 => c.w(sbiw(rng.pick(&[24, 26, 28, 30]), rng.below(64) as u8)),
        36..=41 => {
            let a = rng.below(0x3D) as u8;
            let base = if rng.chance(500) { 0xB000 } else { 0xB800 };
            c.w(io(base, a, rng.reg()));
        }
        42..=45 => {
            let base = if rng.chance(500) { 0x9A00 } else { 0x9800 };
            c.w(bit_io(base, rng.below(32) as u8, rng.below(8) as u8));
        }
        46..=49 => {
            let (a, b, r, d) = (
                rng.below(32) as u8,
                rng.below(8) as u8,
                rng.reg(),
                rng.reg(),
            );
            let skip = match rng.below(5) {
                0 => bit_io(0x9900, a, b), // SBIC
                1 => bit_io(0x9B00, a, b), // SBIS
                2 => sbr(0xFC00, r, b),    // SBRC
                3 => sbr(0xFE00, r, b),    // SBRS
                _ => alu(0x1000, d, r),    // CPSE
            };
            c.w(skip);
            c.w(simple_op(rng));
        }
        50..=57 => {
            let addr = data_addr(rng, pool);
            c.w2(sts(addr, rng.reg()));
        }
        58..=65 => {
            let addr = data_addr(rng, pool);
            c.w2(lds(rng.reg(), addr));
        }
        66..=68 => {
            let s = rng.below(8) as u16;
            c.w(if rng.chance(500) { bset(s) } else { bclr(s) });
        }
        69..=70 => {
            let base = if rng.chance(500) { 0xFA00 } else { 0xF800 };
            c.w(bst_bld(base, rng.reg(), rng.below(8) as u8));
        }
        71..=80 => {
            if rng.chance(500) {
                c.w(ldi(25, rng.below(256) as u8));
                let d = c.pos();
                c.w(one(0x940A, 25));
                c.brne_to(d);
            } else {
                c.w(ldi(24, rng.below(256) as u8));
                c.w(ldi(25, rng.below(3) as u8));
                let d = c.pos();
                c.w(sbiw(24, 1));
                c.brne_to(d);
            }
        }
        81..=84 => c.w(rng.pick(&[SLEEP, WDR, NOP, SEI, CLI])),
        85..=89 => {
            let udr = rng.pick(&env.udrs);
            c.w2(sts(udr, rng.reg()));
        }
        90..=94 => {
            let port = rng.pick(&env.ports);
            c.w2(sts(port, rng.reg()));
        }
        _ => c.w(simple_op(rng)),
    }
}

/// Timer control registers per board: (TCCRnB, TIMSK).
fn timer_regs(mega: bool) -> Vec<(u16, u16)> {
    let mut v = vec![(0x45, 0x6E), (0x81, 0x6F), (0xB1, 0x70)];
    if mega {
        v.extend([(0x91, 0x71), (0xA1, 0x72), (0x121, 0x73)]);
    }
    v
}

/// USART base addresses (UCSRnA at base, UDRn at base + 6).
fn usart_bases(mega: bool) -> Vec<u16> {
    if mega {
        vec![0xC0, 0xC8, 0xD0, 0x130]
    } else {
        vec![0xC0]
    }
}

/// PORT registers (data addresses) that the random stores may write: PORTB, PORTC, PORTD
/// (I/O 0x05, 0x08, 0x0B) and on the Mega PORTE, PORTH, PORTL.
fn port_addrs(mega: bool) -> Vec<u16> {
    let mut v = vec![0x25, 0x28, 0x2B];
    if mega {
        v.extend([0x2E, 0x102, 0x10B]);
    }
    v
}

struct Env {
    pool: Vec<u16>,
    udrs: Vec<u16>,
    ports: Vec<u16>,
}

fn fuzz_program(rng: &mut Rng, mega: bool) -> Vec<u16> {
    let env = Env {
        pool: interesting(),
        udrs: usart_bases(mega).into_iter().map(|b| b + 6).collect(),
        ports: port_addrs(mega),
    };
    let mut c = Code::default();
    if rng.chance(800) {
        // Outputs: DDRB, DDRC, DDRD (and DDRE, DDRH, DDRL on the Mega) with random masks.
        let mut ddrs = vec![0x24, 0x27, 0x2A];
        if mega {
            ddrs.extend([0x2D, 0x101, 0x10A]);
        }
        for d in ddrs {
            c.set(d, rng.below(256) as u8 | 0x0F);
        }
    }
    if rng.chance(600) {
        // USARTs: a small baud divider, TX and RX enabled, some interrupt sources.
        for base in usart_bases(mega) {
            c.set(base + 4, rng.below(4) as u8);
            let ucsrb = rng.pick(&[0x18u8, 0x98, 0x58, 0x38]);
            c.set(base + 1, ucsrb);
        }
    }
    if rng.chance(600) {
        // Prologue: one timer with a fast clock and a random set of interrupts, then SEI.
        let (tccrb, timsk) = rng.pick(&timer_regs(mega));
        let mask = rng.pick(&[0x01u8, 0x03, 0x07, 0x0F, 0x27, 0x2F, 0x3F]);
        c.set(timsk, mask);
        c.set(tccrb, 1 + rng.below(3) as u8);
        c.w(SEI);
    }
    let start = c.pos();
    for _ in 0..60 + rng.below(60) {
        emit(rng, &mut c, &env);
    }
    c.rjmp_to(start);
    c.0
}

fn level(rng: &mut Rng) -> Option<bool> {
    match rng.below(3) {
        0 => None,
        1 => Some(false),
        _ => Some(true),
    }
}

/// Random chunk of 1..=16000 cycles with a random injection (mostly none).
fn fuzz_op(rng: &mut Rng, mega: bool) -> (u64, Op) {
    let n = 1 + rng.below(16_000);
    let op = match rng.below(1000) {
        0..=9 => Op::Reset,
        10..=69 => {
            let usart = rng.below(if mega { 4 } else { 1 }) as usize;
            let len = 1 + rng.below(4) as usize;
            Op::Rx(usart, (0..len).map(|_| rng.below(256) as u8).collect())
        }
        70..=229 => {
            let pin = if rng.chance(400) {
                // ICP pins: Uno 8; Mega 49 (ICP4) and 48 (ICP5).
                if mega {
                    rng.pick(&[48u8, 49])
                } else {
                    8
                }
            } else {
                rng.below(PIN_COUNT as u64) as u8
            };
            Op::Ext(pin, level(rng))
        }
        230..=299 => Op::Ovr(rng.below(PIN_COUNT as u64) as u8, level(rng)),
        300..=359 => {
            let pin = if mega {
                54 + rng.below(16) as u8
            } else {
                14 + rng.below(6) as u8
            };
            Op::Analog(pin, rng.below(500) as f32 / 100.0)
        }
        360..=399 => Op::Spi(rng.below(256) as u8),
        _ => Op::Nothing,
    };
    (n, op)
}

fn fuzz_seeds() -> u64 {
    std::env::var("PINBOARD_FUZZ_SEEDS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(60)
}

fn fuzz(board: &str, mega: bool) -> (usize, usize) {
    let (mut events, mut frames) = (0, 0);
    for seed in 0..fuzz_seeds() {
        let mut rng = Rng(seed * 2 + u64::from(mega));
        let main = fuzz_program(&mut rng, mega);
        let img = image(mega, &main, &[]);
        let label = format!("{board} fuzz seed {seed}");
        let (e, f, _) = run_pair(&label, board, &img, 100_000, move || {
            fuzz_op(&mut rng, mega)
        });
        events += e;
        frames += f;
    }
    (events, frames)
}

#[test]
fn fuzz_uno_matches_stepping() {
    let (events, frames) = fuzz(UNO, false);
    assert!(events > 0, "uno fuzz produced no pin events");
    eprintln!("uno fuzz: {events} pin events, {frames} frames");
}

#[test]
fn fuzz_mega2560_matches_stepping() {
    let (events, frames) = fuzz(MEGA, true);
    assert!(events > 0, "mega fuzz produced no pin events");
    eprintln!("mega fuzz: {events} pin events, {frames} frames");
}
