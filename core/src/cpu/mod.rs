//! AVR CPU core. See `docs/cpu-architecture.md`.
pub mod decode;
pub mod exec;

use crate::board::Board;
pub use decode::{decode, Group, Instruction, Ptr, PtrMode};
use std::fmt;

/// Data-space addresses of CPU-owned I/O registers.
pub const RAMPZ: u16 = 0x5B;
pub const EIND: u16 = 0x5C;
pub const SPL: u16 = 0x5D;
pub const SPH: u16 = 0x5E;
pub const SREG: u16 = 0x5F;

/// SREG bit numbers.
pub mod flag {
    pub const C: u8 = 0;
    pub const Z: u8 = 1;
    pub const N: u8 = 2;
    pub const V: u8 = 3;
    pub const S: u8 = 4;
    pub const H: u8 = 5;
    pub const T: u8 = 6;
    pub const I: u8 = 7;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CpuError {
    /// Instruction is decoded but not implemented yet (see `exec::todo_instr`).
    Unimplemented(String),
    Illegal {
        opcode: u16,
        pc: u32,
    },
    UnsupportedMcu(String),
    MissingMemory,
    ProgramTooLarge {
        bytes: usize,
        capacity: usize,
    },
}

impl fmt::Display for CpuError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CpuError::Unimplemented(n) => write!(f, "instruction {n} not implemented"),
            CpuError::Illegal { opcode, pc } => {
                write!(f, "illegal opcode {opcode:#06X} at word {pc:#X}")
            }
            CpuError::UnsupportedMcu(m) => write!(f, "unsupported MCU {m}"),
            CpuError::MissingMemory => write!(f, "board has no flash/sram sizes"),
            CpuError::ProgramTooLarge { bytes, capacity } => {
                write!(
                    f,
                    "program of {bytes} bytes exceeds flash of {capacity} bytes"
                )
            }
        }
    }
}
impl std::error::Error for CpuError {}

/// Per-MCU constants.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McuConfig {
    pub name: &'static str,
    /// Flash size in 16-bit words.
    pub flash_words: usize,
    /// Total data-space size in bytes (regs + I/O + ext I/O + SRAM).
    pub data_size: usize,
    /// Last data address of the (extended) I/O area; SRAM starts after it.
    pub ext_io_end: u16,
    /// Program counter / return address size in bytes (2 or 3).
    pub pc_bytes: u8,
    /// Words per interrupt vector.
    pub vector_words: u32,
    /// Chip has RAMPZ/EIND and the extended instructions.
    pub extended: bool,
}

impl McuConfig {
    pub fn atmega328p() -> Self {
        McuConfig {
            name: "ATmega328P",
            flash_words: 32768 / 2,
            data_size: 0x900,
            ext_io_end: 0xFF,
            pc_bytes: 2,
            vector_words: 2,
            extended: false,
        }
    }
    pub fn atmega2560() -> Self {
        McuConfig {
            name: "ATmega2560",
            flash_words: 262144 / 2,
            data_size: 0x2200,
            ext_io_end: 0x1FF,
            pc_bytes: 3,
            vector_words: 2,
            extended: true,
        }
    }
    pub fn ramend(&self) -> u16 {
        (self.data_size - 1) as u16
    }
}

/// Hook for peripherals (Phase 2). Called for data addresses `0x20..=ext_io_end`.
/// Defaults behave like plain RAM.
pub trait IoBus {
    /// `stored` is the byte currently held in the data space.
    fn read(&mut self, _addr: u16, stored: u8) -> u8 {
        stored
    }
    /// Returns the value to store in the data space.
    fn write(&mut self, _addr: u16, value: u8, _stored: u8) -> u8 {
        value
    }
    /// Single-bit write used by SBI/CBI: only bit `bit` (0..=7) of the register is written,
    /// to `set`. Real hardware presents just that one bit, so write-1-to-clear flags and
    /// PINx toggles must not see the other bits. Default: read-modify-write through
    /// `read` and `write`. Peripherals override this via `Peripheral::write_bit`.
    fn write_bit(&mut self, addr: u16, bit: u8, set: bool, stored: u8) -> u8 {
        let cur = self.read(addr, stored);
        let m = 1u8 << (bit & 7);
        let v = if set { cur | m } else { cur & !m };
        self.write(addr, v, stored)
    }
    /// Called at an instruction boundary when SREG.I is set. Return (and acknowledge)
    /// the vector number of a pending interrupt (vector 0 is reset).
    fn pending_interrupt(&mut self) -> Option<u8> {
        None
    }
}

/// Plain-RAM bus used until peripherals are attached.
pub struct PlainBus;
impl IoBus for PlainBus {}

/// Predecoded flash word: valid while the cached raw words still match flash.
#[derive(Clone, Copy)]
struct Decoded {
    op: u16,
    next: u16,
    words: u8,
    instr: Instruction,
}

pub struct Cpu {
    pub config: McuConfig,
    /// Program memory, 16-bit words.
    pub flash: Vec<u16>,
    /// Data space: registers, I/O, ext I/O, SRAM.
    pub data: Vec<u8>,
    /// Program counter in words.
    pub pc: u32,
    pub cycles: u64,
    pub io: Box<dyn IoBus>,
    /// Instructions that must still execute before a pending interrupt may be taken
    /// (set to 1 after SEI and RETI).
    pub irq_delay: u8,
    /// Decode cache indexed by word address; revalidated against `flash` on every use, so
    /// direct writes to `flash` stay correct.
    icache: Vec<Decoded>,
}

impl Cpu {
    /// Build from board data (MCU name picks the config; memory sizes come from the board).
    pub fn new(board: &Board) -> Result<Cpu, CpuError> {
        let mut config = match board.mcu.as_str() {
            "ATmega328P" => McuConfig::atmega328p(),
            "ATmega2560" => McuConfig::atmega2560(),
            other => return Err(CpuError::UnsupportedMcu(other.to_string())),
        };
        let mem = board.memory.as_ref().ok_or(CpuError::MissingMemory)?;
        let (flash, sram) = match (mem.flash_bytes, mem.sram_bytes) {
            (Some(f), Some(s)) if f >= 2 => (f as usize, s as usize),
            _ => return Err(CpuError::MissingMemory),
        };
        config.flash_words = flash / 2;
        config.data_size = config.ext_io_end as usize + 1 + sram;
        Ok(Cpu::from_config(config))
    }

    pub fn from_config(config: McuConfig) -> Cpu {
        let mut cpu = Cpu {
            flash: vec![0xFFFF; config.flash_words],
            data: vec![0; config.data_size],
            pc: 0,
            cycles: 0,
            io: Box::new(PlainBus),
            irq_delay: 0,
            icache: Vec::new(),
            config,
        };
        cpu.icache = vec![
            Decoded {
                op: 0,
                next: 0,
                words: 1,
                instr: Instruction::Illegal,
            };
            cpu.flash.len()
        ];
        cpu.reset();
        cpu
    }

    /// Reset: PC = 0, registers/SRAM cleared, SP = RAMEND (convenience; real hardware
    /// leaves SP at 0 and firmware sets it), cycle counter zeroed. Flash is kept.
    pub fn reset(&mut self) {
        self.data.iter_mut().for_each(|b| *b = 0);
        self.pc = 0;
        self.cycles = 0;
        self.irq_delay = 0;
        let ramend = self.config.ramend();
        self.set_sp(ramend);
    }

    /// Load a flash image (bytes, little endian words), e.g. from `hex::load`.
    pub fn load_flash(&mut self, image: &[u8]) -> Result<(), CpuError> {
        let capacity = self.flash.len() * 2;
        if image.len() > capacity {
            return Err(CpuError::ProgramTooLarge {
                bytes: image.len(),
                capacity,
            });
        }
        self.flash.iter_mut().for_each(|w| *w = 0xFFFF);
        for (i, chunk) in image.chunks(2).enumerate() {
            let lo = chunk[0] as u16;
            let hi = chunk.get(1).copied().unwrap_or(0xFF) as u16;
            self.flash[i] = lo | (hi << 8);
        }
        self.reset();
        Ok(())
    }

    pub fn set_io_bus(&mut self, bus: Box<dyn IoBus>) {
        self.io = bus;
    }

    // ---- registers and flags ----
    pub fn reg(&self, n: u8) -> u8 {
        self.data[n as usize]
    }
    pub fn set_reg(&mut self, n: u8, v: u8) {
        self.data[n as usize] = v;
    }
    /// Register pair `n+1:n` as a 16-bit value.
    pub fn reg_pair(&self, n: u8) -> u16 {
        self.reg(n) as u16 | (self.reg(n + 1) as u16) << 8
    }
    pub fn set_reg_pair(&mut self, n: u8, v: u16) {
        self.set_reg(n, v as u8);
        self.set_reg(n + 1, (v >> 8) as u8);
    }
    pub fn sreg(&self) -> u8 {
        self.data[SREG as usize]
    }
    pub fn set_sreg(&mut self, v: u8) {
        self.data[SREG as usize] = v;
    }
    pub fn flag(&self, bit: u8) -> bool {
        self.sreg() & (1 << bit) != 0
    }
    pub fn set_flag(&mut self, bit: u8, on: bool) {
        let s = self.sreg();
        self.set_sreg(if on { s | (1 << bit) } else { s & !(1 << bit) });
    }
    pub fn sp(&self) -> u16 {
        self.data[SPL as usize] as u16 | (self.data[SPH as usize] as u16) << 8
    }
    pub fn set_sp(&mut self, v: u16) {
        self.data[SPL as usize] = v as u8;
        self.data[SPH as usize] = (v >> 8) as u8;
    }

    // ---- data space (goes through the I/O bus for 0x20..=ext_io_end) ----
    pub fn read_data(&mut self, addr: u16) -> u8 {
        let a = addr as usize;
        if a >= self.data.len() {
            return 0;
        }
        if addr >= 0x20 && addr <= self.config.ext_io_end {
            let stored = self.data[a];
            self.io.read(addr, stored)
        } else {
            self.data[a]
        }
    }
    pub fn write_data(&mut self, addr: u16, value: u8) {
        let a = addr as usize;
        if a >= self.data.len() {
            return;
        }
        if addr >= 0x20 && addr <= self.config.ext_io_end {
            let stored = self.data[a];
            self.data[a] = self.io.write(addr, value, stored);
        } else {
            self.data[a] = value;
        }
    }

    /// SBI/CBI write of a single bit (see `IoBus::write_bit`).
    pub fn write_data_bit(&mut self, addr: u16, bit: u8, set: bool) {
        let a = addr as usize;
        if a >= self.data.len() {
            return;
        }
        if addr >= 0x20 && addr <= self.config.ext_io_end {
            let stored = self.data[a];
            self.data[a] = self.io.write_bit(addr, bit & 7, set, stored);
        } else {
            let m = 1u8 << (bit & 7);
            self.data[a] = if set {
                self.data[a] | m
            } else {
                self.data[a] & !m
            };
        }
    }

    // ---- stack ----
    pub fn push8(&mut self, v: u8) {
        let sp = self.sp();
        self.write_data(sp, v);
        self.set_sp(sp.wrapping_sub(1));
    }
    pub fn pop8(&mut self) -> u8 {
        let sp = self.sp().wrapping_add(1);
        self.set_sp(sp);
        self.read_data(sp)
    }
    /// Push a return address (low byte first, so the high byte ends up at the lowest address).
    pub fn push_pc(&mut self, pc: u32) {
        for i in 0..self.config.pc_bytes {
            self.push8((pc >> (8 * i)) as u8);
        }
    }
    pub fn pop_pc(&mut self) -> u32 {
        let mut pc = 0u32;
        for i in (0..self.config.pc_bytes).rev() {
            pc |= (self.pop8() as u32) << (8 * i);
        }
        pc
    }

    /// Wrap a word address to the flash size.
    pub fn wrap_pc(&self, pc: u32) -> u32 {
        pc % self.flash.len() as u32
    }

    /// Execute one instruction (or take one pending interrupt); returns cycles used.
    pub fn step(&mut self) -> Result<u32, CpuError> {
        if self.irq_delay > 0 {
            // One more instruction runs after SEI/RETI before an interrupt is taken.
            self.irq_delay -= 1;
        } else if self.flag(flag::I) {
            if let Some(vector) = self.io.pending_interrupt() {
                // Datasheet "Interrupt Response Time": 4 cycles with a 2-byte PC (328P),
                // 5 with a 3-byte PC (2560). Push PC, clear I, jump to vector * words.
                let cycles = self.config.pc_bytes as u32 + 2;
                let pc = self.pc;
                self.push_pc(pc);
                self.set_flag(flag::I, false);
                self.pc = self.wrap_pc(vector as u32 * self.config.vector_words);
                self.cycles += cycles as u64;
                return Ok(cycles);
            }
        }
        let pc = self.pc;
        let len = self.flash.len();
        let idx = pc as usize % len;
        let op = self.flash[idx];
        let next = self.flash[if idx + 1 == len { 0 } else { idx + 1 }];
        let (instr, words) = match self.icache.get(idx) {
            Some(d) if d.op == op && d.next == next && d.instr != Instruction::Illegal => {
                (d.instr, d.words as u32)
            }
            _ => {
                let instr = decode(op, next);
                if instr == Instruction::Illegal {
                    return Err(CpuError::Illegal { opcode: op, pc });
                }
                let words = instr.words();
                if let Some(slot) = self.icache.get_mut(idx) {
                    *slot = Decoded {
                        op,
                        next,
                        words: words as u8,
                        instr,
                    };
                }
                (instr, words)
            }
        };
        let npc = pc + words;
        self.pc = if npc as usize >= len {
            self.wrap_pc(npc)
        } else {
            npc
        };
        match exec::execute(self, &instr) {
            Ok(c) => {
                if matches!(instr, Instruction::Reti | Instruction::Bset { s: 7 }) {
                    self.irq_delay = 1;
                }
                self.cycles += c as u64;
                Ok(c)
            }
            Err(e) => {
                self.pc = pc;
                Err(e)
            }
        }
    }

    /// Step until at least `cycles` more cycles have elapsed.
    pub fn run_cycles(&mut self, cycles: u64) -> Result<(), CpuError> {
        let target = self.cycles + cycles;
        while self.cycles < target {
            self.step()?;
        }
        Ok(())
    }
}
