//! Bit group (BSET, BCLR, BST, BLD, SBI, CBI) and MCU control (NOP, SLEEP, WDR, BREAK).
use pinboard_core::cpu::exec;
use pinboard_core::cpu::{flag, Cpu, CpuError, Instruction, McuConfig};

fn cpu(words: &[u16]) -> Cpu {
    let mut c = Cpu::from_config(McuConfig::atmega328p());
    c.flash[..words.len()].copy_from_slice(words);
    c
}

/// LDI Rd, k (Rd in 16..=31).
fn ldi(d: u16, k: u8) -> u16 {
    0xE000 | (((k as u16) & 0xF0) << 4) | (((d - 16) & 0xF) << 4) | (k as u16 & 0x0F)
}
/// BSET s (SEC = 0, SEI = 7).
fn bset(s: u16) -> u16 {
    0x9408 | (s << 4)
}
/// BCLR s (CLC = 0, CLI = 7).
fn bclr(s: u16) -> u16 {
    0x9488 | (s << 4)
}
/// BST Rd, b.
fn bst(d: u16, b: u16) -> u16 {
    0xFA00 | (d << 4) | b
}
/// BLD Rd, b.
fn bld(d: u16, b: u16) -> u16 {
    0xF800 | (d << 4) | b
}

#[test]
fn bset_bclr_every_sreg_bit() {
    for s in 0..8u8 {
        // Start from all-clear, then set the single bit.
        let mut c = cpu(&[bset(s as u16)]);
        assert_eq!(c.step().unwrap(), 1);
        assert_eq!(c.sreg(), 1 << s, "BSET {s}");
        assert_eq!(c.pc, 1);

        // Start from all-set, then clear the single bit.
        let mut c = cpu(&[bclr(s as u16)]);
        c.set_sreg(0xFF);
        assert_eq!(c.step().unwrap(), 1);
        assert_eq!(c.sreg(), !(1u8 << s), "BCLR {s}");
    }
}

#[test]
fn bset_bclr_leave_other_bits_alone() {
    let mut c = cpu(&[bset(0), bset(7), bclr(0), bclr(7)]);
    c.set_sreg(0b0101_0010);
    c.step().unwrap(); // SEC
    assert_eq!(c.sreg(), 0b0101_0011);
    c.step().unwrap(); // SEI
    assert_eq!(c.sreg(), 0b1101_0011);
    c.step().unwrap(); // CLC
    assert_eq!(c.sreg(), 0b1101_0010);
    c.step().unwrap(); // CLI
    assert_eq!(c.sreg(), 0b0101_0010);
}

#[test]
fn sei_sets_i_immediately() {
    // The one-instruction delay before a pending interrupt is taken is a Phase 2 item.
    let mut c = cpu(&[bset(7)]);
    c.step().unwrap();
    assert!(c.flag(flag::I));
}

#[test]
fn bst_copies_every_bit_into_t() {
    for b in 0..8u16 {
        for &v in &[0x00u8, 0xFF, 0x5A, 0xA5] {
            let want = (v >> b) & 1 != 0;
            let mut c = cpu(&[ldi(16, v), bst(16, b)]);
            c.step().unwrap();
            c.set_flag(flag::T, !want); // start with T opposite to the expected result
            assert_eq!(c.step().unwrap(), 1);
            assert_eq!(c.flag(flag::T), want, "BST r16({v:#04X}), {b}");
            assert_eq!(c.reg(16), v, "BST must not modify Rd");
            assert_eq!(c.cycles, 2, "LDI + BST");
        }
    }
}

#[test]
fn bst_leaves_other_sreg_bits_alone() {
    let mut c = cpu(&[bst(16, 3)]);
    c.set_reg(16, 0x08);
    c.set_sreg(0b1010_0101);
    c.step().unwrap();
    assert_eq!(c.sreg(), 0b1010_0101 | (1 << flag::T));
}

#[test]
fn bld_loads_t_into_every_bit() {
    for b in 0..8u16 {
        for &t in &[false, true] {
            for &v in &[0x00u8, 0xFF, 0x5A] {
                let mut c = cpu(&[ldi(16, v), bld(16, b)]);
                c.step().unwrap();
                c.set_flag(flag::T, t);
                assert_eq!(c.step().unwrap(), 1);
                let mask = 1u8 << b;
                let want = if t { v | mask } else { v & !mask };
                assert_eq!(c.reg(16), want, "BLD r16 bit {b}, T={t}, start {v:#04X}");
                assert_eq!(c.cycles, 2);
            }
        }
    }
}

#[test]
fn bst_then_bld_round_trip_between_registers() {
    // BST r16,7 copies bit 7 of 0x80 into T; BLD r17,0 stores T into bit 0 of r17.
    let mut c = cpu(&[ldi(16, 0x80), ldi(17, 0x00), bst(16, 7), bld(17, 0)]);
    c.run_cycles(4).unwrap();
    assert_eq!(c.reg(17), 0x01);
    assert!(c.flag(flag::T));
}

#[test]
fn bld_keeps_sreg_unchanged() {
    let mut c = cpu(&[bld(16, 4)]);
    c.set_reg(16, 0x00);
    c.set_sreg(0b0110_1011);
    c.step().unwrap();
    assert_eq!(c.sreg(), 0b0110_1011);
}

#[test]
fn sbi_cbi_still_work() {
    // SBI 0x05,2 ; CBI 0x05,2 (I/O address 5 = data 0x25)
    let mut c = cpu(&[0x9A2A, 0x982A]);
    c.step().unwrap();
    assert_eq!(c.data[0x25], 0x04);
    assert_eq!(c.cycles, 2);
    c.step().unwrap();
    assert_eq!(c.data[0x25], 0x00);
    assert_eq!(c.cycles, 4);
}

#[test]
fn nop_sleep_wdr_break_take_one_cycle_and_keep_state() {
    for (op, name) in [
        (0x0000u16, "NOP"),
        (0x9588, "SLEEP"),
        (0x95A8, "WDR"),
        (0x9598, "BREAK"),
    ] {
        let mut c = cpu(&[op, 0x0000]);
        c.set_reg(5, 0x42);
        c.set_sreg(0b1001_0110);
        let sreg0 = c.sreg();
        let sp0 = c.sp();
        assert_eq!(c.step().unwrap(), 1, "{name} cycles");
        assert_eq!(c.cycles, 1, "{name} cycle counter");
        assert_eq!(c.pc, 1, "{name} advances pc");
        assert_eq!(c.reg(5), 0x42, "{name} leaves registers alone");
        assert_eq!(c.sreg(), sreg0, "{name} leaves SREG alone");
        assert_eq!(c.sp(), sp0, "{name} leaves SP alone");
    }
}

#[test]
fn execute_never_panics_on_out_of_range_operands() {
    // Bit numbers are masked to 0..=7, so hand-built operands cannot panic.
    let mut c = Cpu::from_config(McuConfig::atmega328p());
    for s in 0..=255u8 {
        let _ = exec::execute(&mut c, &Instruction::Bset { s });
        let _ = exec::execute(&mut c, &Instruction::Bclr { s });
        let _ = exec::execute(&mut c, &Instruction::Bst { d: 0, b: s });
        let _ = exec::execute(&mut c, &Instruction::Bld { d: 0, b: s });
        let _ = exec::execute(&mut c, &Instruction::Sbi { a: 0, b: s });
        let _ = exec::execute(&mut c, &Instruction::Cbi { a: 0, b: s });
    }
}

#[test]
fn des_and_spm_stay_unimplemented() {
    let mut c = cpu(&[0x94FB]); // DES 15
    assert_eq!(c.step(), Err(CpuError::Unimplemented("DES".into())));
    assert_eq!(c.pc, 0, "pc restored on error");
    let mut c = cpu(&[0x95E8]); // SPM (LoadStore group, still todo)
    assert_eq!(c.step(), Err(CpuError::Unimplemented("SPM".into())));
}
