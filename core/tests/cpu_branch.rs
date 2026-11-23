use pinboard_core::cpu::{flag, Cpu, CpuError, McuConfig};

/// Both parts: ATmega328P (Uno, 2-byte PC) and ATmega2560 (Mega, 3-byte PC).
fn configs() -> [McuConfig; 2] {
    [McuConfig::atmega328p(), McuConfig::atmega2560()]
}

fn cpu(cfg: McuConfig, words: &[u16]) -> Cpu {
    let mut c = Cpu::from_config(cfg);
    c.flash[..words.len()].copy_from_slice(words);
    c
}

/// Check the return address `ret` sits on the stack and SP moved down by `pc_bytes`.
/// Low byte is pushed first (highest address), so byte i (from the top) is `ret >> 8i`.
fn expect_stack(c: &Cpu, ret: u32) {
    let ramend = c.config.ramend() as usize;
    let n = c.config.pc_bytes as usize;
    for i in 0..n {
        assert_eq!(c.data[ramend - i], (ret >> (8 * i)) as u8, "stack byte {i}");
    }
    assert_eq!(c.sp(), (ramend - n) as u16, "SP after push");
}

/// Stack pointer at reset (RAMEND) with nothing pushed.
fn expect_empty_stack(c: &Cpu) {
    assert_eq!(c.sp(), c.config.ramend(), "SP unchanged");
}

// ---- JMP / CALL / RET / RETI ----

#[test]
fn jmp_both_configs() {
    for cfg in configs() {
        // JMP 0x100
        let mut c = cpu(cfg, &[0x940C, 0x0100]);
        assert_eq!(c.step().unwrap(), 3);
        assert_eq!(c.pc, 0x100);
        expect_empty_stack(&c);
    }
}

#[test]
fn jmp_wraps_at_flash_end() {
    for cfg in configs() {
        let len = cfg.flash_words as u32;
        let k = len + 5; // word address beyond flash wraps to 5
                         // JMP opcode: 1001 010k kkkk 110k, k = 22-bit address; high bits in the opcode.
        let op = 0x940C | ((((k >> 17) & 0x1F) as u16) << 4) | (((k >> 16) & 1) as u16);
        let mut c = cpu(cfg, &[op, k as u16]);
        assert_eq!(c.step().unwrap(), 3);
        assert_eq!(c.pc, 5);
    }
}

#[test]
fn call_ret_both_configs() {
    for cfg in configs() {
        let n = cfg.pc_bytes as u32;
        // CALL 0x100 at word 0 (2 words), return address = 2
        let mut c = cpu(cfg, &[0x940E, 0x0100]);
        c.flash[0x100] = 0x9508; // RET
        assert_eq!(c.step().unwrap(), 2 + n, "CALL cycles");
        assert_eq!(c.pc, 0x100);
        expect_stack(&c, 2);
        assert_eq!(c.step().unwrap(), 2 + n, "RET cycles");
        assert_eq!(c.pc, 2);
        expect_empty_stack(&c);
    }
}

#[test]
fn icall_ijmp_both_configs() {
    for cfg in configs() {
        let n = cfg.pc_bytes as u32;
        // IJMP to Z=0x42
        let mut c = cpu(cfg.clone(), &[0x9409]);
        c.set_reg_pair(30, 0x42);
        assert_eq!(c.step().unwrap(), 2, "IJMP cycles");
        assert_eq!(c.pc, 0x42);
        expect_empty_stack(&c);

        // ICALL to Z=0x42 from word 0; return address = 1
        let mut c = cpu(cfg, &[0x9509]);
        c.set_reg_pair(30, 0x42);
        assert_eq!(c.step().unwrap(), 1 + n, "ICALL cycles");
        assert_eq!(c.pc, 0x42);
        expect_stack(&c, 1);
    }
}

#[test]
fn eijmp_eicall_mega_only() {
    // ATmega2560: EIND:Z is the 22-bit target. EIND=1, Z=0x0010 -> word 0x1_0010.
    let mega = McuConfig::atmega2560();
    let mut c = cpu(mega.clone(), &[0x9419]);
    c.write_data(0x5C, 1); // EIND
    c.set_reg_pair(30, 0x0010);
    assert_eq!(c.step().unwrap(), 2, "EIJMP cycles");
    assert_eq!(c.pc, 0x1_0010);
    expect_empty_stack(&c);

    let mut c = cpu(mega, &[0x9519]);
    c.write_data(0x5C, 1);
    c.set_reg_pair(30, 0x0010);
    assert_eq!(c.step().unwrap(), 4, "EICALL cycles");
    assert_eq!(c.pc, 0x1_0010);
    expect_stack(&c, 1);
}

#[test]
fn eijmp_eicall_uno_illegal() {
    // ATmega328P has no EIND: opcodes are reserved and must not execute.
    let uno = McuConfig::atmega328p();
    let mut c = cpu(uno.clone(), &[0x9419]);
    c.set_reg_pair(30, 0x0010);
    assert_eq!(
        c.step().unwrap_err(),
        CpuError::Illegal {
            opcode: 0x9419,
            pc: 0
        }
    );
    assert_eq!(c.pc, 0, "PC restored");
    expect_empty_stack(&c);

    let mut c = cpu(uno, &[0x9519]);
    assert_eq!(
        c.step().unwrap_err(),
        CpuError::Illegal {
            opcode: 0x9519,
            pc: 0
        }
    );
    expect_empty_stack(&c);
}

#[test]
fn reti_sets_i_both_configs() {
    for cfg in configs() {
        let n = cfg.pc_bytes as u32;
        // CALL 0x10 (return address 2), RETI at 0x10
        let mut c = cpu(cfg, &[0x940E, 0x0010]);
        c.flash[0x10] = 0x9518; // RETI
        assert!(!c.flag(flag::I));
        assert_eq!(c.step().unwrap(), 2 + n); // CALL
        assert_eq!(c.step().unwrap(), 2 + n, "RETI cycles");
        assert_eq!(c.pc, 2);
        assert!(c.flag(flag::I), "RETI must set I");
        expect_empty_stack(&c);
    }
}

#[test]
fn ret_does_not_set_i() {
    for cfg in configs() {
        let mut c = cpu(cfg, &[0x940E, 0x0010]);
        c.flash[0x10] = 0x9508; // RET
        c.step().unwrap();
        c.step().unwrap();
        assert!(!c.flag(flag::I));
    }
}

// ---- RCALL/RET wrap at flash end ----

#[test]
fn ret_target_wraps_to_flash() {
    for cfg in configs() {
        let len = cfg.flash_words as u32;
        // Push return address len+7 (wraps to 7) by hand, then RET.
        let mut c = cpu(cfg, &[0x9508]);
        c.push_pc(len + 7);
        assert_eq!(c.step().unwrap(), 2 + c.config.pc_bytes as u32);
        assert_eq!(c.pc, 7);
    }
}

// ---- skip instructions ----

#[test]
fn cpse_not_equal_no_skip() {
    for cfg in configs() {
        // CPSE r2, r3 ; NOP
        let mut c = cpu(cfg, &[0x1023, 0x0000]);
        c.set_reg(2, 1);
        c.set_reg(3, 2);
        assert_eq!(c.step().unwrap(), 1);
        assert_eq!(c.pc, 1);
    }
}

#[test]
fn cpse_equal_skips_one_word() {
    for cfg in configs() {
        // CPSE r2, r3 ; NOP ; NOP
        let mut c = cpu(cfg, &[0x1023, 0x0000, 0x0000]);
        c.set_reg(2, 0x55);
        c.set_reg(3, 0x55);
        assert_eq!(c.step().unwrap(), 2);
        assert_eq!(c.pc, 2);
    }
}

#[test]
fn cpse_equal_skips_two_word_jmp() {
    for cfg in configs() {
        // CPSE r2, r3 ; JMP 0x0005 ; NOP  -> skips the 2-word JMP
        let mut c = cpu(cfg, &[0x1023, 0x940C, 0x0005, 0x0000]);
        c.set_reg(2, 0x55);
        c.set_reg(3, 0x55);
        assert_eq!(c.step().unwrap(), 3);
        assert_eq!(c.pc, 3);
    }
}

#[test]
fn cpse_equal_skips_two_word_lds() {
    for cfg in configs() {
        // CPSE r2, r3 ; LDS r0, 0x0100 ; NOP
        let mut c = cpu(cfg, &[0x1023, 0x9000, 0x0100, 0x0000]);
        c.set_reg(2, 7);
        c.set_reg(3, 7);
        assert_eq!(c.step().unwrap(), 3);
        assert_eq!(c.pc, 3);
    }
}

#[test]
fn sbrc_sbrs_both_configs() {
    // SBRC r2, 1 = 0xFC21 ; SBRS r2, 1 = 0xFE21
    for cfg in configs() {
        // SBRC, bit 1 clear -> skip NOP
        let mut c = cpu(cfg.clone(), &[0xFC21, 0x0000, 0x0000]);
        c.set_reg(2, 0x00);
        assert_eq!(c.step().unwrap(), 2);
        assert_eq!(c.pc, 2);

        // SBRC, bit 1 set -> no skip
        let mut c = cpu(cfg.clone(), &[0xFC21, 0x0000]);
        c.set_reg(2, 0x02);
        assert_eq!(c.step().unwrap(), 1);
        assert_eq!(c.pc, 1);

        // SBRS, bit 1 set -> skip 2-word CALL
        let mut c = cpu(cfg.clone(), &[0xFE21, 0x940E, 0x0100, 0x0000]);
        c.set_reg(2, 0x02);
        assert_eq!(c.step().unwrap(), 3);
        assert_eq!(c.pc, 3);

        // SBRS, bit 1 clear -> no skip
        let mut c = cpu(cfg, &[0xFE21, 0x0000]);
        c.set_reg(2, 0x00);
        assert_eq!(c.step().unwrap(), 1);
        assert_eq!(c.pc, 1);
    }
}

#[test]
fn sbic_sbis_both_configs() {
    // SBIC 1, 0 = 0x9908 ; SBIS 1, 1 = 0x9B09. I/O addr 1 is data 0x21.
    for cfg in configs() {
        // SBIC: bit 0 of I/O 1 clear -> skip NOP
        let mut c = cpu(cfg.clone(), &[0x9908, 0x0000, 0x0000]);
        c.write_data(0x21, 0b10);
        assert_eq!(c.step().unwrap(), 2);
        assert_eq!(c.pc, 2);

        // SBIC: bit 0 set -> no skip
        let mut c = cpu(cfg.clone(), &[0x9908, 0x0000]);
        c.write_data(0x21, 0b01);
        assert_eq!(c.step().unwrap(), 1);
        assert_eq!(c.pc, 1);

        // SBIS: bit 1 set -> skip 2-word JMP
        let mut c = cpu(cfg.clone(), &[0x9B09, 0x940C, 0x0100, 0x0000]);
        c.write_data(0x21, 0b10);
        assert_eq!(c.step().unwrap(), 3);
        assert_eq!(c.pc, 3);

        // SBIS: bit 1 clear -> no skip
        let mut c = cpu(cfg, &[0x9B09, 0x0000]);
        c.write_data(0x21, 0b00);
        assert_eq!(c.step().unwrap(), 1);
        assert_eq!(c.pc, 1);
    }
}

#[test]
fn skip_wraps_at_flash_end() {
    for cfg in configs() {
        let len = cfg.flash_words;
        // CPSE at the last word skips the NOP at word 0 -> PC = 1.
        let mut c = cpu(cfg, &[0x0000]);
        c.flash[len - 1] = 0x1023; // CPSE r2, r3
        c.flash[0] = 0x0000; // NOP (skipped)
        c.pc = (len - 1) as u32;
        c.set_reg(2, 9);
        c.set_reg(3, 9);
        assert_eq!(c.step().unwrap(), 2);
        assert_eq!(c.pc, 1);
    }
}
