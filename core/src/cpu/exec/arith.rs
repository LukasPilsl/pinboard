//! Arithmetic group: ADD, ADC, ADIW, SUB, SUBI, SBC, SBCI, SBIW, INC, DEC, NEG,
//! MUL*, FMUL*, CP, CPC, CPI. Implemented: all of them.
use super::{todo_instr, ExecResult};
use crate::cpu::{flag, Cpu, Instruction};

fn bit(v: u8, n: u8) -> bool {
    v & (1 << n) != 0
}

/// Set H, V, N, S, Z, C for `res = a + b` (ADD/ADC flag semantics, carry-in already in `res`).
fn add_flags(cpu: &mut Cpu, a: u8, b: u8, res: u8) {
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
}

/// Set H, V, N, S, Z, C for `r = d - k` (SUB/CP/SUBI/CPI flag semantics).
/// Z is set from the result alone (CPC/SBC/SBCI must instead only clear Z: see `sbc_flags`).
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

/// SBC/SBCI/CPC: subtraction flags, but Z is only cleared when the result is nonzero.
/// Z is never set here, so multi-byte compares chain correctly.
fn sbc_flags(cpu: &mut Cpu, d: u8, k: u8, r: u8) {
    let z = cpu.flag(flag::Z) && r == 0;
    sub_flags(cpu, d, k, r);
    cpu.set_flag(flag::Z, z);
}

/// Flags shared by ADIW and SBIW: V, N, S, Z, C (H is untouched).
fn word_flags(cpu: &mut Cpu, res: u16, v: bool, c: bool) {
    let n = res & 0x8000 != 0;
    cpu.set_flag(flag::V, v);
    cpu.set_flag(flag::N, n);
    cpu.set_flag(flag::S, n ^ v);
    cpu.set_flag(flag::Z, res == 0);
    cpu.set_flag(flag::C, c);
}

/// MUL family: store the 16-bit product (optionally shifted left by 1 for FMUL*)
/// in R1:R0. C is bit 15 of the product before any shift, Z is the stored result being 0.
fn store_product(cpu: &mut Cpu, prod: u16, fractional: bool) -> ExecResult {
    let res = if fractional { prod << 1 } else { prod };
    cpu.set_flag(flag::C, prod & 0x8000 != 0);
    cpu.set_flag(flag::Z, res == 0);
    cpu.set_reg_pair(0, res);
    Ok(2)
}

pub fn execute(cpu: &mut Cpu, instr: &Instruction) -> ExecResult {
    match *instr {
        Instruction::Add { d, r } => add(cpu, d, r),
        Instruction::Adc { d, r } => adc(cpu, d, r),
        Instruction::Adiw { d, k } => adiw(cpu, d, k),
        Instruction::Sub { d, r } => sub(cpu, d, r),
        Instruction::Subi { d, k } => subi(cpu, d, k),
        Instruction::Sbc { d, r } => sbc(cpu, d, r),
        Instruction::Sbci { d, k } => sbci(cpu, d, k),
        Instruction::Sbiw { d, k } => sbiw(cpu, d, k),
        Instruction::Inc { d } => inc(cpu, d),
        Instruction::Dec { d } => dec(cpu, d),
        Instruction::Neg { d } => neg(cpu, d),
        Instruction::Mul { d, r } => mul(cpu, d, r),
        Instruction::Muls { d, r } => muls(cpu, d, r),
        Instruction::Mulsu { d, r } => mulsu(cpu, d, r),
        Instruction::Fmul { d, r } => fmul(cpu, d, r),
        Instruction::Fmuls { d, r } => fmuls(cpu, d, r),
        Instruction::Fmulsu { d, r } => fmulsu(cpu, d, r),
        Instruction::Cp { d, r } => cp(cpu, d, r),
        Instruction::Cpc { d, r } => cpc(cpu, d, r),
        Instruction::Cpi { d, k } => cpi(cpu, d, k),
        _ => todo_instr(instr),
    }
}

fn add(cpu: &mut Cpu, d: u8, r: u8) -> ExecResult {
    let (a, b) = (cpu.reg(d), cpu.reg(r));
    let res = a.wrapping_add(b);
    add_flags(cpu, a, b, res);
    cpu.set_reg(d, res);
    Ok(1)
}

fn adc(cpu: &mut Cpu, d: u8, r: u8) -> ExecResult {
    let (a, b) = (cpu.reg(d), cpu.reg(r));
    let carry = cpu.flag(flag::C) as u8;
    let res = a.wrapping_add(b).wrapping_add(carry);
    add_flags(cpu, a, b, res);
    cpu.set_reg(d, res);
    Ok(1)
}

/// ADIW Rd+1:Rd, K (Rd is 24, 26, 28 or 30; K is 0..=63).
fn adiw(cpu: &mut Cpu, d: u8, k: u8) -> ExecResult {
    let a = cpu.reg_pair(d);
    let k = k as u16;
    let res = a.wrapping_add(k);
    let v = a & 0x8000 == 0 && res & 0x8000 != 0;
    let c = a as u32 + k as u32 > 0xFFFF;
    word_flags(cpu, res, v, c);
    cpu.set_reg_pair(d, res);
    Ok(2)
}

/// SBIW Rd+1:Rd, K (Rd is 24, 26, 28 or 30; K is 0..=63).
fn sbiw(cpu: &mut Cpu, d: u8, k: u8) -> ExecResult {
    let a = cpu.reg_pair(d);
    let k = k as u16;
    let res = a.wrapping_sub(k);
    let v = a & 0x8000 != 0 && res & 0x8000 == 0;
    let c = k > a;
    word_flags(cpu, res, v, c);
    cpu.set_reg_pair(d, res);
    Ok(2)
}

fn sub(cpu: &mut Cpu, d: u8, r: u8) -> ExecResult {
    let (a, b) = (cpu.reg(d), cpu.reg(r));
    let res = a.wrapping_sub(b);
    sub_flags(cpu, a, b, res);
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

fn sbc(cpu: &mut Cpu, d: u8, r: u8) -> ExecResult {
    let (a, b) = (cpu.reg(d), cpu.reg(r));
    let carry = cpu.flag(flag::C) as u8;
    let res = a.wrapping_sub(b).wrapping_sub(carry);
    sbc_flags(cpu, a, b, res);
    cpu.set_reg(d, res);
    Ok(1)
}

fn sbci(cpu: &mut Cpu, d: u8, k: u8) -> ExecResult {
    let a = cpu.reg(d);
    let carry = cpu.flag(flag::C) as u8;
    let res = a.wrapping_sub(k).wrapping_sub(carry);
    sbc_flags(cpu, a, k, res);
    cpu.set_reg(d, res);
    Ok(1)
}

fn cp(cpu: &mut Cpu, d: u8, r: u8) -> ExecResult {
    let (a, b) = (cpu.reg(d), cpu.reg(r));
    sub_flags(cpu, a, b, a.wrapping_sub(b));
    Ok(1)
}

fn cpc(cpu: &mut Cpu, d: u8, r: u8) -> ExecResult {
    let (a, b) = (cpu.reg(d), cpu.reg(r));
    let carry = cpu.flag(flag::C) as u8;
    sbc_flags(cpu, a, b, a.wrapping_sub(b).wrapping_sub(carry));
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

/// NEG: Rd = 0 - Rd. H = R3 | Rd3 (borrow from bit 3), V = (result == 0x80), C = (result != 0).
fn neg(cpu: &mut Cpu, d: u8) -> ExecResult {
    let a = cpu.reg(d);
    let res = 0u8.wrapping_sub(a);
    let h = bit(res, 3) | bit(a, 3);
    let v = res == 0x80;
    let n = bit(res, 7);
    cpu.set_flag(flag::H, h);
    cpu.set_flag(flag::V, v);
    cpu.set_flag(flag::N, n);
    cpu.set_flag(flag::S, n ^ v);
    cpu.set_flag(flag::Z, res == 0);
    cpu.set_flag(flag::C, res != 0);
    cpu.set_reg(d, res);
    Ok(1)
}

fn mul(cpu: &mut Cpu, d: u8, r: u8) -> ExecResult {
    let prod = cpu.reg(d) as u16 * cpu.reg(r) as u16;
    store_product(cpu, prod, false)
}

fn muls(cpu: &mut Cpu, d: u8, r: u8) -> ExecResult {
    let prod = (cpu.reg(d) as i8 as i16).wrapping_mul(cpu.reg(r) as i8 as i16) as u16;
    store_product(cpu, prod, false)
}

fn mulsu(cpu: &mut Cpu, d: u8, r: u8) -> ExecResult {
    let prod = (cpu.reg(d) as i8 as i16).wrapping_mul(cpu.reg(r) as i16) as u16;
    store_product(cpu, prod, false)
}

fn fmul(cpu: &mut Cpu, d: u8, r: u8) -> ExecResult {
    let prod = cpu.reg(d) as u16 * cpu.reg(r) as u16;
    store_product(cpu, prod, true)
}

fn fmuls(cpu: &mut Cpu, d: u8, r: u8) -> ExecResult {
    let prod = (cpu.reg(d) as i8 as i16).wrapping_mul(cpu.reg(r) as i8 as i16) as u16;
    store_product(cpu, prod, true)
}

fn fmulsu(cpu: &mut Cpu, d: u8, r: u8) -> ExecResult {
    let prod = (cpu.reg(d) as i8 as i16).wrapping_mul(cpu.reg(r) as i16) as u16;
    store_product(cpu, prod, true)
}
