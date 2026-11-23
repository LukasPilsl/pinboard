//! MCU control group: NOP, SLEEP, WDR, BREAK, DES. Implemented so far: NOP.
use super::{todo_instr, ExecResult};
use crate::cpu::{Cpu, Instruction};

pub fn execute(_cpu: &mut Cpu, instr: &Instruction) -> ExecResult {
    match *instr {
        Instruction::Nop => Ok(1),
        _ => todo_instr(instr),
    }
}
