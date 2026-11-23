//! Bit group: SBI, CBI, BST, BLD, BSET, BCLR. Implemented: all six.
//! BSET/BCLR cover the SEC/CLC/SEZ/CLZ/SEN/CLN/SEV/CLV/SES/CLS/SEH/CLH/SET/CLT/SEI/CLI
//! aliases (they are the same opcode; only the disassembly name differs).
use super::{todo_instr, ExecResult};
use crate::cpu::{flag, Cpu, Instruction};

pub fn execute(cpu: &mut Cpu, instr: &Instruction) -> ExecResult {
    match *instr {
        Instruction::Sbi { a, b } => {
            let addr = 0x20 + a as u16;
            let v = cpu.read_data(addr) | (1 << (b & 7));
            cpu.write_data(addr, v);
            Ok(2)
        }
        Instruction::Cbi { a, b } => {
            let addr = 0x20 + a as u16;
            let v = cpu.read_data(addr) & !(1 << (b & 7));
            cpu.write_data(addr, v);
            Ok(2)
        }
        // BST: T <- bit b of Rd.
        Instruction::Bst { d, b } => {
            let t = (cpu.reg(d) >> (b & 7)) & 1 != 0;
            cpu.set_flag(flag::T, t);
            Ok(1)
        }
        // BLD: bit b of Rd <- T.
        Instruction::Bld { d, b } => {
            let b = b & 7;
            let v = cpu.reg(d);
            let v = if cpu.flag(flag::T) {
                v | (1 << b)
            } else {
                v & !(1 << b)
            };
            cpu.set_reg(d, v);
            Ok(1)
        }
        // BSET/BCLR: SREG bit s <- 1 / 0. Setting I here is immediate; the
        // "interrupts are enabled after the next instruction" delay is a Phase 2
        // item (needs a one-instruction interrupt blackout in `Cpu::step`).
        Instruction::Bset { s } => {
            cpu.set_flag(s & 7, true);
            Ok(1)
        }
        Instruction::Bclr { s } => {
            cpu.set_flag(s & 7, false);
            Ok(1)
        }
        _ => todo_instr(instr),
    }
}
