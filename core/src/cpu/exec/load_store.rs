//! Load/store/move group: MOV, MOVW, LDI, LDS, STS, LD, ST, LDD, STD, LPM, ELPM, SPM,
//! IN, OUT, PUSH, POP, XCH, LAS, LAC, LAT.
//! Implemented so far: MOV, LDI, IN, OUT, PUSH, POP.
use super::{todo_instr, ExecResult};
use crate::cpu::{Cpu, Instruction};

pub fn execute(cpu: &mut Cpu, instr: &Instruction) -> ExecResult {
    match *instr {
        Instruction::Mov { d, r } => {
            let v = cpu.reg(r);
            cpu.set_reg(d, v);
            Ok(1)
        }
        Instruction::Ldi { d, k } => {
            cpu.set_reg(d, k);
            Ok(1)
        }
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
