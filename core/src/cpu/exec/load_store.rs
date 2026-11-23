//! Load/store/move group: MOV, MOVW, LDI, LDS, STS, LD, ST, LDD, STD, LPM, ELPM, SPM,
//! IN, OUT, PUSH, POP, XCH, LAS, LAC, LAT.
//! Implemented so far: MOV, MOVW, LDI, LDS, STS, LD, ST, LDD, STD, LPM, ELPM, XCH, LAS,
//! LAC, LAT, IN, OUT, PUSH, POP. SPM is still a stub.
//!
//! Undefined cases from the datasheet (destination register is the pointer register)
//! are resolved as: pointer update first, then the loaded value is written to Rd.
use super::{todo_instr, ExecResult};
use crate::cpu::{Cpu, CpuError, Instruction, Ptr, PtrMode, RAMPZ};

/// Low register of an index pair: X = R27:R26, Y = R29:R28, Z = R31:R30.
fn ptr_reg(ptr: Ptr) -> u8 {
    match ptr {
        Ptr::X => 26,
        Ptr::Y => 28,
        Ptr::Z => 30,
    }
}

/// Effective data address of an indirect access, and the pointer value to store
/// afterwards (`None` for plain mode). Pre-decrement is applied before the access.
fn indirect(cpu: &Cpu, ptr: Ptr, mode: PtrMode) -> (u16, Option<u16>) {
    let p = cpu.reg_pair(ptr_reg(ptr));
    match mode {
        PtrMode::Plain => (p, None),
        PtrMode::PostInc => (p, Some(p.wrapping_add(1))),
        PtrMode::PreDec => {
            let a = p.wrapping_sub(1);
            (a, Some(a))
        }
    }
}

fn ld_indirect(cpu: &mut Cpu, d: u8, ptr: Ptr, mode: PtrMode) -> ExecResult {
    let (addr, new_ptr) = indirect(cpu, ptr, mode);
    let v = cpu.read_data(addr);
    if let Some(p) = new_ptr {
        cpu.set_reg_pair(ptr_reg(ptr), p);
    }
    cpu.set_reg(d, v);
    Ok(2)
}

fn st_indirect(cpu: &mut Cpu, r: u8, ptr: Ptr, mode: PtrMode) -> ExecResult {
    let v = cpu.reg(r);
    let (addr, new_ptr) = indirect(cpu, ptr, mode);
    cpu.write_data(addr, v);
    if let Some(p) = new_ptr {
        cpu.set_reg_pair(ptr_reg(ptr), p);
    }
    Ok(2)
}

/// LDD Rd, Y/Z+q (q = 0 is plain LD); the pointer is not modified.
fn ldd(cpu: &mut Cpu, d: u8, ptr: Ptr, q: u8) -> ExecResult {
    let addr = cpu.reg_pair(ptr_reg(ptr)).wrapping_add(q as u16);
    let v = cpu.read_data(addr);
    cpu.set_reg(d, v);
    Ok(2)
}

/// STD Y/Z+q, Rr (q = 0 is plain ST); the pointer is not modified.
fn std(cpu: &mut Cpu, r: u8, ptr: Ptr, q: u8) -> ExecResult {
    let v = cpu.reg(r);
    let addr = cpu.reg_pair(ptr_reg(ptr)).wrapping_add(q as u16);
    cpu.write_data(addr, v);
    Ok(2)
}

/// Byte at byte address `addr` of flash. Addresses wrap at the flash size; the low byte
/// of each word is at the even address. Erased flash reads as 0xFF.
fn flash_byte(cpu: &Cpu, addr: u32) -> u8 {
    let bytes = cpu.flash.len() * 2;
    if bytes == 0 {
        return 0xFF;
    }
    let a = addr as usize % bytes;
    let w = cpu.flash[a / 2];
    if a.is_multiple_of(2) {
        w as u8
    } else {
        (w >> 8) as u8
    }
}

/// LPM Rd, Z (+): byte at flash address Z.
fn lpm(cpu: &mut Cpu, d: u8, inc: bool) -> ExecResult {
    let z = cpu.reg_pair(30);
    let v = flash_byte(cpu, z as u32);
    if inc {
        cpu.set_reg_pair(30, z.wrapping_add(1));
    }
    cpu.set_reg(d, v);
    Ok(3)
}

/// ELPM Rd, Z (+): byte at flash address RAMPZ:Z. Post-increment carries into RAMPZ.
/// ATmega328P has no ELPM: the opcode is reserved there and returns `Illegal`.
/// `cpu.pc` points past this one-word instruction, so the instruction word is `pc - 1`.
fn elpm(cpu: &mut Cpu, d: u8, inc: bool) -> ExecResult {
    if !cpu.config.extended {
        let len = cpu.flash.len() as u32;
        let base: u16 = if inc { 0x9007 } else { 0x9006 };
        let opcode = base | (d as u16) << 4;
        return Err(CpuError::Illegal {
            opcode,
            pc: (cpu.pc + len - 1) % len,
        });
    }
    let z = cpu.reg_pair(30) as u32;
    let addr = ((cpu.read_data(RAMPZ) as u32) << 16) | z;
    let v = flash_byte(cpu, addr);
    if inc {
        let next = addr.wrapping_add(1) & 0xFF_FFFF;
        cpu.set_reg_pair(30, next as u16);
        cpu.write_data(RAMPZ, (next >> 16) as u8);
    }
    cpu.set_reg(d, v);
    Ok(3)
}

/// XCH/LAS/LAC/LAT are XMEGA-only: reserved on every ATmega part.
/// `cpu.pc` points past this one-word instruction, so the instruction word is `pc - 1`.
fn atomic_illegal(cpu: &Cpu, base: u16, d: u8) -> ExecResult {
    let len = cpu.flash.len() as u32;
    Err(CpuError::Illegal {
        opcode: base | (d as u16) << 4,
        pc: (cpu.pc + len - 1) % len,
    })
}

pub fn execute(cpu: &mut Cpu, instr: &Instruction) -> ExecResult {
    match *instr {
        Instruction::Mov { d, r } => {
            let v = cpu.reg(r);
            cpu.set_reg(d, v);
            Ok(1)
        }
        Instruction::Movw { d, r } => {
            let v = cpu.reg_pair(r);
            cpu.set_reg_pair(d, v);
            Ok(1)
        }
        Instruction::Ldi { d, k } => {
            cpu.set_reg(d, k);
            Ok(1)
        }
        Instruction::Lds { d, k } => {
            let v = cpu.read_data(k);
            cpu.set_reg(d, v);
            Ok(2)
        }
        Instruction::Sts { k, r } => {
            let v = cpu.reg(r);
            cpu.write_data(k, v);
            Ok(2)
        }
        Instruction::Ld { d, ptr, mode } => ld_indirect(cpu, d, ptr, mode),
        Instruction::St { r, ptr, mode } => st_indirect(cpu, r, ptr, mode),
        Instruction::Ldd { d, ptr, q } => ldd(cpu, d, ptr, q),
        Instruction::Std { r, ptr, q } => std(cpu, r, ptr, q),
        Instruction::Lpm { d, inc } => lpm(cpu, d, inc),
        Instruction::Elpm { d, inc } => elpm(cpu, d, inc),
        Instruction::Xch { d } => atomic_illegal(cpu, 0x9204, d),
        Instruction::Las { d } => atomic_illegal(cpu, 0x9205, d),
        Instruction::Lac { d } => atomic_illegal(cpu, 0x9206, d),
        Instruction::Lat { d } => atomic_illegal(cpu, 0x9207, d),
        Instruction::In { d, a } => {
            let v = cpu.read_data(0x20 + a as u16);
            cpu.set_reg(d, v);
            Ok(1)
        }
        Instruction::Out { a, r } => {
            let v = cpu.reg(r);
            cpu.write_data(0x20 + a as u16, v);
            Ok(1)
        }
        Instruction::Push { r } => {
            let v = cpu.reg(r);
            cpu.push8(v);
            Ok(2)
        }
        Instruction::Pop { d } => {
            let v = cpu.pop8();
            cpu.set_reg(d, v);
            Ok(2)
        }
        _ => todo_instr(instr),
    }
}
