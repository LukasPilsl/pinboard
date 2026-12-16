use pinboard_core::board::Board;
use pinboard_core::cpu::{flag, Cpu, CpuError, McuConfig};
use pinboard_core::mcu::{Ctx, Mcu, McuError, Peripheral};
use std::cell::RefCell;
use std::ops::RangeInclusive;
use std::rc::Rc;

const CTRL: u16 = 0xE0; // write N: fire vector 5 after N more cycles; read: ticked cycles (low byte)
const PLAIN: u16 = 0xE5; // unowned I/O address: plain RAM

const NOP: u16 = 0x0000;
const SEI: u16 = 0x9478;
const RETI: u16 = 0x9518;
const RJMP_SELF: u16 = 0xCFFF;
const LDI_R16: u16 = 0xE000; // ldi r16, K (K < 16)
const STS_R16: u16 = 0x9300;
const LDS_R17: u16 = 0x9110;

type Log = Rc<RefCell<Vec<u32>>>;

/// Test peripheral: counts cycles and raises a vector after a programmed delay.
struct Counter {
    addrs: [RangeInclusive<u16>; 1],
    vector: u8,
    total: u64,
    deadline: Option<u64>,
    log: Log,
}

impl Counter {
    // One address range by design: `addresses()` returns a list of ranges.
    #[allow(clippy::single_range_in_vec_init)]
    fn new(addr: u16, vector: u8, log: Log) -> Self {
        Counter {
            addrs: [addr..=addr],
            vector,
            total: 0,
            deadline: None,
            log,
        }
    }
}

impl Peripheral for Counter {
    fn addresses(&self) -> &[RangeInclusive<u16>] {
        &self.addrs
    }
    fn read(&mut self, _addr: u16, _stored: u8, _ctx: &mut Ctx) -> u8 {
        self.total as u8
    }
    fn write(&mut self, _addr: u16, value: u8, _stored: u8, _ctx: &mut Ctx) -> u8 {
        self.deadline = Some(self.total + value as u64);
        value
    }
    fn tick(&mut self, cycles: u32, ctx: &mut Ctx) {
        self.log.borrow_mut().push(cycles);
        self.total += cycles as u64;
        if self.deadline.is_some_and(|d| self.total >= d) {
            self.deadline = None;
            ctx.irq.raise(self.vector);
        }
    }
    fn reset(&mut self) {
        self.total = 0;
        self.deadline = None;
    }
}

fn mcu_with(cfg: McuConfig, words: &[u16]) -> (Mcu, Log) {
    let log: Log = Rc::default();
    let mut cpu = Cpu::from_config(cfg);
    cpu.flash[..words.len()].copy_from_slice(words);
    let mcu = Mcu::new(cpu, vec![Box::new(Counter::new(CTRL, 5, log.clone()))]).unwrap();
    (mcu, log)
}

fn uno(words: &[u16]) -> (Mcu, Log) {
    mcu_with(McuConfig::atmega328p(), words)
}

/// Flash image with ISR stubs (`RETI`) at the given vectors (2 words per vector).
fn image(main: &[u16], isr_vectors: &[usize]) -> Vec<u16> {
    let mut v = vec![NOP; 64];
    v[..main.len()].copy_from_slice(main);
    for &n in isr_vectors {
        v[n * 2] = RETI;
    }
    v
}

#[test]
fn reads_writes_routed_and_ticks_are_exact() {
    let prog = [
        0xE304,  // ldi r16, 0x34 (1 cycle)
        STS_R16, // sts CTRL, r16 (2 cycles)
        CTRL, LDS_R17, // lds r17, CTRL (2 cycles)
        CTRL, STS_R16, // sts PLAIN, r16 (2 cycles)
        PLAIN, RJMP_SELF, // 2 cycles
    ];
    let (mut m, log) = uno(&prog);
    let mut cycles = Vec::new();
    for _ in 0..5 {
        cycles.push(m.step().unwrap());
    }
    assert_eq!(cycles, [1, 2, 2, 2, 2]);
    assert_eq!(
        *log.borrow(),
        cycles,
        "tick gets the exact instruction cycles"
    );
    // LDS returned the peripheral's value (cycles ticked before the load = 1 + 2 = 3),
    // not the stored byte (0x34 written to CTRL).
    assert_eq!(m.cpu.reg(17), 3);
    assert_eq!(m.cpu.data[CTRL as usize], 0x34);
    // Unowned I/O address is plain RAM.
    assert_eq!(m.cpu.data[PLAIN as usize], 0x34);
    // run_cycles keeps ticking.
    m.run_cycles(10).unwrap();
    let total: u32 = log.borrow().iter().sum();
    assert_eq!(total as u64, m.cpu.cycles);
}

#[test]
fn peripheral_raises_irq_and_cpu_takes_it() {
    // SEI; r16=4; CTRL=4 (fires 4 cycles after the write); loop.
    let prog = [SEI, LDI_R16 | 0x4, STS_R16, CTRL, RJMP_SELF];
    let (mut m, _) = uno(&image(&prog, &[5]));
    m.step().unwrap(); // SEI
    m.step().unwrap(); // LDI
    m.step().unwrap(); // STS (2): deadline = 6 cycles, fires after the RJMP
    let mut entered = None;
    for _ in 0..6 {
        let pc_before = m.cpu.pc;
        let c = m.step().unwrap();
        if c == 4 {
            entered = Some(pc_before);
            break;
        }
    }
    assert!(entered.is_some(), "interrupt taken");
    assert_eq!(m.cpu.pc, 10, "vector 5 * 2 words");
    assert!(!m.cpu.flag(flag::I));
}

#[test]
fn interrupt_taken_after_sei_plus_one_instruction() {
    let prog = [NOP, SEI, NOP, NOP, NOP];
    let (mut m, log) = uno(&image(&prog, &[5]));
    m.with_irq(|i| i.raise(5));
    m.step().unwrap(); // NOP: I clear
    m.step().unwrap(); // SEI
    assert_eq!(m.cpu.pc, 2);
    assert_eq!(m.step().unwrap(), 1, "one instruction runs after SEI");
    assert_eq!(m.cpu.pc, 3);
    let sp = m.cpu.sp();
    assert_eq!(m.step().unwrap(), 4, "entry: 4 cycles, 2-byte PC");
    assert_eq!(m.cpu.pc, 10);
    assert_eq!(m.cpu.sp(), sp - 2);
    assert!(!m.cpu.flag(flag::I));
    assert_eq!(*log.borrow().last().unwrap(), 4, "entry cycles are ticked");
    assert!(!m.with_irq(|i| i.is_pending(5)), "flag cleared on entry");
}

#[test]
fn entry_takes_five_cycles_with_three_byte_pc() {
    let prog = [SEI, NOP, NOP];
    let (mut m, _) = mcu_with(McuConfig::atmega2560(), &image(&prog, &[5]));
    m.with_irq(|i| i.raise(5));
    m.step().unwrap(); // SEI
    m.step().unwrap(); // NOP
    let sp = m.cpu.sp();
    assert_eq!(m.step().unwrap(), 5);
    assert_eq!(m.cpu.sp(), sp - 3);
    assert_eq!(m.cpu.pc, 10);
}

#[test]
fn reti_reenables_with_one_instruction_delay() {
    let prog = [SEI, NOP, NOP, NOP];
    let (mut m, _) = uno(&image(&prog, &[5]));
    m.with_irq(|i| i.raise(5));
    m.step().unwrap(); // SEI
    m.step().unwrap(); // NOP
    assert_eq!(m.step().unwrap(), 4); // entry, pc = 10
    m.with_irq(|i| i.raise(5)); // pending again while in the ISR
    assert_eq!(m.step().unwrap(), 4, "RETI takes 4 cycles");
    assert!(m.cpu.flag(flag::I), "RETI sets I");
    assert_eq!(m.cpu.pc, 2);
    assert_eq!(m.step().unwrap(), 1, "one instruction after RETI first");
    assert_eq!(m.cpu.pc, 3);
    assert_eq!(m.step().unwrap(), 4, "then the pending interrupt");
    assert_eq!(m.cpu.pc, 10);
}

#[test]
fn lowest_vector_has_priority() {
    let prog = [SEI, RJMP_SELF];
    let (mut m, _) = uno(&image(&prog, &[3, 7, 9]));
    m.with_irq(|i| {
        i.raise(9);
        i.raise(3);
        i.raise(7);
        assert_eq!(i.pending_interrupt(), Some(3));
    });
    let mut order = Vec::new();
    for _ in 0..30 {
        let c = m.step().unwrap();
        // Entry clears I; RETI (also 4 cycles) sets it.
        if c == 4 && !m.cpu.flag(flag::I) {
            order.push(m.cpu.pc / 2);
        }
    }
    assert_eq!(order, [3, 7, 9]);
}

#[test]
fn address_ownership_is_checked() {
    let log: Log = Rc::default();
    let cpu = Cpu::from_config(McuConfig::atmega328p());
    let r = Mcu::new(
        cpu,
        vec![
            Box::new(Counter::new(CTRL, 5, log.clone())),
            Box::new(Counter::new(CTRL, 6, log.clone())),
        ],
    );
    assert!(matches!(
        r,
        Err(McuError::AddressConflict {
            addr: 0xE0,
            first: 0,
            second: 1
        })
    ));
    let cpu = Cpu::from_config(McuConfig::atmega328p());
    let r = Mcu::new(cpu, vec![Box::new(Counter::new(0x10, 5, log.clone()))]);
    assert!(matches!(r, Err(McuError::AddressOutOfRange { .. })));
}

#[test]
fn pin_bus_levels_and_events() {
    let (m, _) = uno(&[NOP]);
    m.with_pins(|p| {
        assert!(!p.read_pin(13));
        p.set_mcu(13, false, false, true); // input with pull-up
        assert!(p.read_pin(13));
        p.set_external(13, Some(false));
        assert!(!p.read_pin(13));
        assert!(p.drain_events().is_empty(), "inputs log nothing");
        p.set_mcu(13, true, true, false);
        p.set_mcu(13, true, true, false); // no change, no event
        p.set_mcu(13, true, false, false);
        let ev = p.drain_events();
        assert_eq!(ev.len(), 2);
        assert_eq!((ev[0].pin, ev[0].driven), (13, Some(true)));
        assert_eq!(ev[1].driven, Some(false));
        assert!(p.drain_events().is_empty());
        p.set_external_analog(54, 2.5);
        assert_eq!(p.read_analog(54), 2.5);
    });
}

#[test]
fn mcu_reset_clears_peripheral_and_irq() {
    let (mut m, _) = uno(&image(&[SEI, RJMP_SELF], &[5]));
    m.with_irq(|i| i.raise(5));
    m.reset();
    assert!(!m.with_irq(|i| i.is_pending(5)));
    assert_eq!(m.cpu.pc, 0);
}

#[test]
fn cpu_new_rejects_tiny_flash() {
    let mut b = Board::load(format!(
        "{}/../boards/uno/board.toml",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap();
    b.memory.as_mut().unwrap().flash_bytes = Some(1);
    assert!(matches!(Cpu::new(&b), Err(CpuError::MissingMemory)));
}
