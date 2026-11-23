//! Logic and shift group: AND, ANDI, OR, ORI, EOR, COM, LSR, ASR, ROR, SWAP.
//! CLR, TST, LSL and ROL are aliases decoded as EOR, AND, ADD and ADC (see arith.rs).
use super::{todo_instr, ExecResult};
use crate::cpu::{flag, Cpu, Instruction};

fn bit(v: u8, n: u8) -> bool {
    v & (1 << n) != 0
}

/// AND/OR/EOR/ANDI/ORI/COM flag rules: V cleared, N = R7, S = N, Z from result.
/// C and H are left alone here (COM sets C afterwards).
fn logic_flags(cpu: &mut Cpu, res: u8) {
    let n = bit(res, 7);
    cpu.set_flag(flag::V, false);
    cpu.set_flag(flag::N, n);
    cpu.set_flag(flag::S, n);
    cpu.set_flag(flag::Z, res == 0);
}

/// Shift flag rules (LSR/ASR/ROR): C = old R0, N = R7 of result,
/// V = N xor C, S = N xor V, Z from result.
fn shift_flags(cpu: &mut Cpu, res: u8, c: bool) {
    let n = bit(res, 7);
    let v = n ^ c;
    cpu.set_flag(flag::C, c);
    cpu.set_flag(flag::N, n);
    cpu.set_flag(flag::V, v);
    cpu.set_flag(flag::S, n ^ v);
    cpu.set_flag(flag::Z, res == 0);
}

/// Two-operand logic op: `Rd = f(Rd, rhs)`.
fn logic(cpu: &mut Cpu, d: u8, rhs: u8, f: fn(u8, u8) -> u8) -> ExecResult {
    let res = f(cpu.reg(d), rhs);
    logic_flags(cpu, res);
    cpu.set_reg(d, res);
    Ok(1)
}

/// Shift op: `f(Rd, carry_in)` gives the result; C out is the old bit 0.
fn shift(cpu: &mut Cpu, d: u8, f: fn(u8, bool) -> u8) -> ExecResult {
    let a = cpu.reg(d);
    let carry_in = cpu.flag(flag::C);
    let res = f(a, carry_in);
    shift_flags(cpu, res, bit(a, 0));
    cpu.set_reg(d, res);
    Ok(1)
}

pub fn execute(cpu: &mut Cpu, instr: &Instruction) -> ExecResult {
    match *instr {
        Instruction::And { d, r } => {
            let rhs = cpu.reg(r);
            logic(cpu, d, rhs, |a, b| a & b)
        }
        Instruction::Or { d, r } => {
            let rhs = cpu.reg(r);
            logic(cpu, d, rhs, |a, b| a | b)
        }
        Instruction::Eor { d, r } => {
            let rhs = cpu.reg(r);
            logic(cpu, d, rhs, |a, b| a ^ b)
        }
        Instruction::Andi { d, k } => logic(cpu, d, k, |a, b| a & b),
        Instruction::Ori { d, k } => logic(cpu, d, k, |a, b| a | b),
        Instruction::Com { d } => com(cpu, d),
        Instruction::Lsr { d } => shift(cpu, d, |a, _| a >> 1),
        Instruction::Asr { d } => shift(cpu, d, |a, _| (a >> 1) | (a & 0x80)),
        Instruction::Ror { d } => shift(cpu, d, |a, c| (a >> 1) | ((c as u8) << 7)),
        Instruction::Swap { d } => swap(cpu, d),
        _ => todo_instr(instr),
    }
}

/// COM: one's complement. Sets C, clears V; N, Z, S from result.
fn com(cpu: &mut Cpu, d: u8) -> ExecResult {
    let res = !cpu.reg(d);
    logic_flags(cpu, res);
    cpu.set_flag(flag::C, true);
    cpu.set_reg(d, res);
    Ok(1)
}

/// SWAP: exchange nibbles. No flags affected.
fn swap(cpu: &mut Cpu, d: u8) -> ExecResult {
    let res = cpu.reg(d).rotate_left(4);
    cpu.set_reg(d, res);
    Ok(1)
}
