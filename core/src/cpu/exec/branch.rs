//! Branch group: RJMP, RCALL, JMP, CALL, IJMP, ICALL, EIJMP, EICALL, RET, RETI,
//! CPSE, SBRC/SBRS, SBIC/SBIS, BRBS/BRBC. Implemented so far: RJMP, RCALL, RET, BRBS, BRBC.
//! On entry `cpu.pc` already points past the instruction.
use super::{todo_instr, ExecResult};
use crate::cpu::{Cpu, Instruction};

pub fn execute(cpu: &mut Cpu, instr: &Instruction) -> ExecResult {
    match *instr {
        Instruction::Rjmp { k } => rjmp(cpu, k),
        Instruction::Rcall { k } => rcall(cpu, k),
        Instruction::Ret => ret(cpu),
        Instruction::Brbs { s, k } => {
            let cond = cpu.flag(s);
            branch_if(cpu, cond, k)
        }
        Instruction::Brbc { s, k } => {
            let cond = !cpu.flag(s);
            branch_if(cpu, cond, k)
        }
        _ => todo_instr(instr),
    }
}

fn rel(cpu: &Cpu, k: i16) -> u32 {
    cpu.wrap_pc((cpu.pc as i64 + k as i64).rem_euclid(cpu.flash.len() as i64) as u32)
}

fn rjmp(cpu: &mut Cpu, k: i16) -> ExecResult {
    cpu.pc = rel(cpu, k);
    Ok(2)
}

/// 3 cycles with a 2-byte PC, 4 with a 3-byte PC.
fn rcall(cpu: &mut Cpu, k: i16) -> ExecResult {
    let ret = cpu.pc;
    cpu.push_pc(ret);
    cpu.pc = rel(cpu, k);
    Ok(1 + cpu.config.pc_bytes as u32)
}

/// 4 cycles with a 2-byte PC, 5 with a 3-byte PC.
fn ret(cpu: &mut Cpu) -> ExecResult {
    let pc = cpu.pop_pc();
    cpu.pc = cpu.wrap_pc(pc);
    Ok(2 + cpu.config.pc_bytes as u32)
}

/// 1 cycle if not taken, 2 if taken.
fn branch_if(cpu: &mut Cpu, cond: bool, k: i16) -> ExecResult {
    if cond {
        cpu.pc = rel(cpu, k);
        Ok(2)
    } else {
        Ok(1)
    }
}
