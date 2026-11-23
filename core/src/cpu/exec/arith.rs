//! Arithmetic group: ADD, ADC, ADIW, SUB, SUBI, SBC, SBCI, SBIW, INC, DEC, NEG,
//! MUL*, FMUL*, CP, CPC, CPI. Implemented so far: ADD, SUBI, CPI, INC, DEC.
use super::{todo_instr, ExecResult};
use crate::cpu::{flag, Cpu, Instruction};

fn bit(v: u8, n: u8) -> bool {
    v & (1 << n) != 0
}

/// Set H, V, N, S, Z, C for `r = d - k` (SUB/CP/SUBI/CPI flag semantics).
/// Z is set from the result alone (CPC/SBC/SBCI must instead only clear Z).
fn sub_flags(cpu: &mut Cpu, d: u8, k: u8, r: u8) {
    let h = (!bit(d, 3) & bit(k, 3)) | (bit(k, 3) & bit(r, 3)) | (bit(r, 3) & !bit(d, 3));
    let v = (bit(d, 7) & !bit(k, 7) & !bit(r, 7)) | (!bit(d, 7) & bit(k, 7) & bit(r, 7));
    let c = (!bit(d, 7) & bit(k, 7)) | (bit(k, 7) & bit(r, 7)) | (bit(r, 7) & !bit(d, 7));
    let n = bit(r, 7);
    cpu.set_flag(flag::H, h);
    cpu.set_flag(flag::V, v);
    cpu.set_flag(flag::N, n);
    cpu.set_flag(flag::S, n ^ v);
    cpu.set_flag(flag::Z, r == 0);
    cpu.set_flag(flag::C, c);
}

pub fn execute(cpu: &mut Cpu, instr: &Instruction) -> ExecResult {
    match *instr {
        Instruction::Add { d, r } => add(cpu, d, r),
        Instruction::Subi { d, k } => subi(cpu, d, k),
        Instruction::Cpi { d, k } => cpi(cpu, d, k),
        Instruction::Inc { d } => inc(cpu, d),
        Instruction::Dec { d } => dec(cpu, d),
        _ => todo_instr(instr),
    }
}

fn add(cpu: &mut Cpu, d: u8, r: u8) -> ExecResult {
    let (a, b) = (cpu.reg(d), cpu.reg(r));
    let res = a.wrapping_add(b);
    let h = (bit(a, 3) & bit(b, 3)) | (bit(b, 3) & !bit(res, 3)) | (!bit(res, 3) & bit(a, 3));
    let v = (bit(a, 7) & bit(b, 7) & !bit(res, 7)) | (!bit(a, 7) & !bit(b, 7) & bit(res, 7));
    let c = (bit(a, 7) & bit(b, 7)) | (bit(b, 7) & !bit(res, 7)) | (!bit(res, 7) & bit(a, 7));
    let n = bit(res, 7);
    cpu.set_flag(flag::H, h);
    cpu.set_flag(flag::V, v);
    cpu.set_flag(flag::N, n);
    cpu.set_flag(flag::S, n ^ v);
    cpu.set_flag(flag::Z, res == 0);
    cpu.set_flag(flag::C, c);
    cpu.set_reg(d, res);
    Ok(1)
}

fn subi(cpu: &mut Cpu, d: u8, k: u8) -> ExecResult {
    let a = cpu.reg(d);
    let res = a.wrapping_sub(k);
    sub_flags(cpu, a, k, res);
    cpu.set_reg(d, res);
    Ok(1)
}

fn cpi(cpu: &mut Cpu, d: u8, k: u8) -> ExecResult {
    let a = cpu.reg(d);
    sub_flags(cpu, a, k, a.wrapping_sub(k));
    Ok(1)
}

/// INC/DEC leave H and C untouched.
fn inc_dec_flags(cpu: &mut Cpu, res: u8, v: bool) {
    let n = bit(res, 7);
    cpu.set_flag(flag::V, v);
    cpu.set_flag(flag::N, n);
    cpu.set_flag(flag::S, n ^ v);
    cpu.set_flag(flag::Z, res == 0);
}

fn inc(cpu: &mut Cpu, d: u8) -> ExecResult {
    let res = cpu.reg(d).wrapping_add(1);
    inc_dec_flags(cpu, res, res == 0x80);
    cpu.set_reg(d, res);
    Ok(1)
}

fn dec(cpu: &mut Cpu, d: u8) -> ExecResult {
    let res = cpu.reg(d).wrapping_sub(1);
    inc_dec_flags(cpu, res, res == 0x7F);
    cpu.set_reg(d, res);
    Ok(1)
}
