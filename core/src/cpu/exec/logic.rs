//! Logic and shift group: AND, ANDI, OR, ORI, EOR, COM, LSR, ASR, ROR, SWAP.
//! Nothing implemented yet: add a match arm per instruction.
use super::{todo_instr, ExecResult};
use crate::cpu::{Cpu, Instruction};

pub fn execute(_cpu: &mut Cpu, instr: &Instruction) -> ExecResult {
    todo_instr(instr)
}
