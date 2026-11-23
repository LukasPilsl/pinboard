//! Branch group: RJMP, RCALL, JMP, CALL, IJMP, ICALL, EIJMP, EICALL, RET, RETI,
//! CPSE, SBRC/SBRS, SBIC/SBIS, BRBS/BRBC. Implemented: all of them.
//! On entry `cpu.pc` already points past the instruction.
use super::{todo_instr, ExecResult};
use crate::cpu::{decode, Cpu, CpuError, Instruction, EIND};

/// Opcodes of the extended-only instructions, used to report `Illegal` on parts without EIND.
const EIJMP_OP: u16 = 0x9419;
const EICALL_OP: u16 = 0x9519;

pub fn execute(cpu: &mut Cpu, instr: &Instruction) -> ExecResult {
    match *instr {
        Instruction::Rjmp { k } => rjmp(cpu, k),
        Instruction::Rcall { k } => rcall(cpu, k),
        Instruction::Jmp { k } => jmp(cpu, k),
        Instruction::Call { k } => call(cpu, k),
        Instruction::Ijmp => ijmp(cpu),
        Instruction::Icall => icall(cpu),
        Instruction::Eijmp => eijmp(cpu),
        Instruction::Eicall => eicall(cpu),
        Instruction::Ret => ret(cpu),
        Instruction::Reti => reti(cpu),
        Instruction::Cpse { d, r } => {
            let skip = cpu.reg(d) == cpu.reg(r);
            skip_if(cpu, skip)
        }
        Instruction::Sbrc { r, b } => {
            let skip = cpu.reg(r) & (1 << b) == 0;
            skip_if(cpu, skip)
        }
        Instruction::Sbrs { r, b } => {
            let skip = cpu.reg(r) & (1 << b) != 0;
            skip_if(cpu, skip)
        }
        Instruction::Sbic { a, b } => {
            let skip = cpu.read_data(0x20 + a as u16) & (1 << b) == 0;
            skip_if(cpu, skip)
        }
        Instruction::Sbis { a, b } => {
            let skip = cpu.read_data(0x20 + a as u16) & (1 << b) != 0;
            skip_if(cpu, skip)
        }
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

/// Absolute jump, 3 cycles. `k` is a word address (22 bits on the Mega).
fn jmp(cpu: &mut Cpu, k: u32) -> ExecResult {
    cpu.pc = cpu.wrap_pc(k);
    Ok(3)
}

/// Absolute call, 4 cycles with a 2-byte PC, 5 with a 3-byte PC.
fn call(cpu: &mut Cpu, k: u32) -> ExecResult {
    let ret = cpu.pc;
    cpu.push_pc(ret);
    cpu.pc = cpu.wrap_pc(k);
    Ok(2 + cpu.config.pc_bytes as u32)
}

/// Indirect jump to Z, 2 cycles.
fn ijmp(cpu: &mut Cpu) -> ExecResult {
    cpu.pc = cpu.wrap_pc(cpu.reg_pair(30) as u32);
    Ok(2)
}

/// Indirect call to Z, 3 cycles with a 2-byte PC, 4 with a 3-byte PC.
fn icall(cpu: &mut Cpu) -> ExecResult {
    let ret = cpu.pc;
    cpu.push_pc(ret);
    cpu.pc = cpu.wrap_pc(cpu.reg_pair(30) as u32);
    Ok(1 + cpu.config.pc_bytes as u32)
}

/// EIND:Z as a word address (EIND supplies bits 16 and up).
fn eind_z(cpu: &mut Cpu) -> u32 {
    let eind = cpu.read_data(EIND) as u32;
    (eind << 16) | cpu.reg_pair(30) as u32
}

/// Returns `Illegal` on parts without EIND (ATmega328P/Uno): the opcode is reserved there.
/// `cpu.pc` points past this one-word instruction, so the instruction word is `pc - 1`.
fn require_extended(cpu: &Cpu, opcode: u16) -> Result<(), CpuError> {
    if cpu.config.extended {
        Ok(())
    } else {
        let len = cpu.flash.len() as u32;
        Err(CpuError::Illegal {
            opcode,
            pc: (cpu.pc + len - 1) % len,
        })
    }
}

/// Extended indirect jump to EIND:Z, 2 cycles. ATmega2560 only.
fn eijmp(cpu: &mut Cpu) -> ExecResult {
    require_extended(cpu, EIJMP_OP)?;
    let target = eind_z(cpu);
    cpu.pc = cpu.wrap_pc(target);
    Ok(2)
}

/// Extended indirect call to EIND:Z, 4 cycles. ATmega2560 only (3-byte PC).
fn eicall(cpu: &mut Cpu) -> ExecResult {
    require_extended(cpu, EICALL_OP)?;
    let ret = cpu.pc;
    cpu.push_pc(ret);
    let target = eind_z(cpu);
    cpu.pc = cpu.wrap_pc(target);
    Ok(4)
}

/// 4 cycles with a 2-byte PC, 5 with a 3-byte PC.
fn ret(cpu: &mut Cpu) -> ExecResult {
    let pc = cpu.pop_pc();
    cpu.pc = cpu.wrap_pc(pc);
    Ok(2 + cpu.config.pc_bytes as u32)
}

/// Like RET, and sets the global interrupt enable (SREG.I). Same timing as RET.
fn reti(cpu: &mut Cpu) -> ExecResult {
    let pc = cpu.pop_pc();
    cpu.pc = cpu.wrap_pc(pc);
    cpu.set_flag(crate::cpu::flag::I, true);
    Ok(2 + cpu.config.pc_bytes as u32)
}

/// Skip the next instruction if `skip`. Cycles: 1 if not skipped; otherwise 1 + the skipped
/// instruction's length in words (2 for a 1-word, 3 for a 2-word instruction).
fn skip_if(cpu: &mut Cpu, skip: bool) -> ExecResult {
    if !skip {
        return Ok(1);
    }
    let len = cpu.flash.len();
    let at = cpu.pc as usize;
    let op = cpu.flash[at % len];
    let next = cpu.flash[(at + 1) % len];
    let words = decode(op, next).words();
    cpu.pc = cpu.wrap_pc(cpu.pc + words);
    Ok(1 + words)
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
