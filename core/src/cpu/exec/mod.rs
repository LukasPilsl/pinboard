//! Executor: routes an instruction to its group file. To implement an instruction,
//! edit ONLY its group file (add a fn and a match arm there).
pub mod arith;
pub mod bit;
pub mod branch;
pub mod load_store;
pub mod logic;
pub mod mcu_control;

use super::{Cpu, CpuError, Group, Instruction};

/// Result of executing one instruction: cycles consumed.
pub type ExecResult = Result<u32, CpuError>;

pub fn execute(cpu: &mut Cpu, instr: &Instruction) -> ExecResult {
    match instr.group() {
        Group::Arith => arith::execute(cpu, instr),
        Group::Logic => logic::execute(cpu, instr),
        Group::Branch => branch::execute(cpu, instr),
        Group::LoadStore => load_store::execute(cpu, instr),
        Group::Bit => bit::execute(cpu, instr),
        Group::McuControl => mcu_control::execute(cpu, instr),
    }
}

/// Placeholder for every instruction that is decoded but not yet implemented.
pub fn todo_instr(instr: &Instruction) -> ExecResult {
    Err(CpuError::Unimplemented(instr.name()))
}
