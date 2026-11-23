//! MCU control group: NOP, SLEEP, WDR, BREAK, DES. Implemented: NOP, SLEEP, WDR, BREAK.
//! Not implemented: DES (AES round, only on AES-capable parts; returns Unimplemented).
//! SPM is in the LoadStore group (`exec/load_store.rs`), not here, and is still todo.
//! Phase 6 hooks (SLEEP/WDR/BREAK effects) are not wired: no sleep state or watchdog
//! exists in `Cpu` yet, so these only consume their cycle.
use super::{todo_instr, ExecResult};
use crate::cpu::{Cpu, Instruction};

pub fn execute(_cpu: &mut Cpu, instr: &Instruction) -> ExecResult {
    match *instr {
        Instruction::Nop => Ok(1),
        // Sleep mode entry is a Phase 6 hook; no sleep state in Cpu yet.
        Instruction::Sleep => Ok(1),
        // Watchdog reset is a Phase 6 hook; no watchdog model yet.
        Instruction::Wdr => Ok(1),
        // BREAK halts only with an on-chip debugger; a no-op on a normal part.
        Instruction::Break => Ok(1),
        _ => todo_instr(instr),
    }
}
