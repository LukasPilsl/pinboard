//! Bit group: SBI, CBI, BST, BLD, BSET, BCLR. Implemented so far: SBI, CBI (2 cycles each).
use super::{todo_instr, ExecResult};
use crate::cpu::{Cpu, Instruction};

pub fn execute(cpu: &mut Cpu, instr: &Instruction) -> ExecResult {
    match *instr {
        Instruction::Sbi { a, b } => {
            let addr = 0x20 + a as u16;
            let v = cpu.read_data(addr) | (1 << b);
            cpu.write_data(addr, v);
            Ok(2)
        }
        Instruction::Cbi { a, b } => {
            let addr = 0x20 + a as u16;
            let v = cpu.read_data(addr) & !(1 << b);
            cpu.write_data(addr, v);
            Ok(2)
        }
        _ => todo_instr(instr),
    }
}
