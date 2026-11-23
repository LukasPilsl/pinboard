use pinboard_core::cpu::{flag, Cpu, CpuError, IoBus, McuConfig};

fn cpu(words: &[u16]) -> Cpu {
    let mut c = Cpu::from_config(McuConfig::atmega328p());
    c.flash[..words.len()].copy_from_slice(words);
    c
}

fn run(c: &mut Cpu, n: usize) {
    for _ in 0..n {
        c.step().unwrap();
    }
}

/// SREG flags as a "HSVNZC" string of 0/1.
fn flags(c: &Cpu) -> String {
    [flag::H, flag::S, flag::V, flag::N, flag::Z, flag::C]
        .iter()
        .map(|f| if c.flag(*f) { '1' } else { '0' })
        .collect()
}

fn imm(base: u16, k: u8) -> u16 {
    base | ((k as u16 & 0xF0) << 4) | (k as u16 & 0xF)
}
/// LDI r16, k
fn ldi16(k: u8) -> u16 {
    imm(0xE000, k)
}
/// LDI r17, k
fn ldi17(k: u8) -> u16 {
    imm(0xE010, k)
}

const ADD_R16_R17: u16 = 0x0F01;

#[test]
fn nop_ldi_mov() {
    let mut c = cpu(&[0x0000, ldi16(0xA5), 0x2F10]); // NOP; LDI r16; MOV r17, r16
    assert_eq!(c.step().unwrap(), 1);
    assert_eq!(c.step().unwrap(), 1);
    assert_eq!(c.reg(16), 0xA5);
    assert_eq!(c.step().unwrap(), 1);
    assert_eq!(c.reg(17), 0xA5);
    assert_eq!(c.pc, 3);
    assert_eq!(c.cycles, 3);
}

#[test]
fn add_flags() {
    // (a, b, result, HSVNZC)
    let cases: &[(u8, u8, u8, &str)] = &[
        (0x80, 0x80, 0x00, "011011"),
        (0x0F, 0x01, 0x10, "100000"),
        (0x7F, 0x01, 0x80, "101100"),
        (0xFF, 0x01, 0x00, "100011"),
    ];
    for (a, b, want, fl) in cases {
        let mut c = cpu(&[ldi16(*a), ldi17(*b), ADD_R16_R17]);
        run(&mut c, 2);
        assert_eq!(c.step().unwrap(), 1);
        assert_eq!(c.reg(16), *want, "{a:#x}+{b:#x}");
        assert_eq!(flags(&c), *fl, "{a:#x}+{b:#x}");
    }
}

#[test]
fn subi_flags() {
    let subi = |k: u8| imm(0x5000, k);
    let cases: &[(u8, u8, u8, &str)] = &[
        (0x00, 1, 0xFF, "110101"),
        (0x80, 1, 0x7F, "111000"),
        (0x05, 5, 0x00, "000010"),
    ];
    for (a, k, want, fl) in cases {
        let mut c = cpu(&[ldi16(*a), subi(*k)]);
        run(&mut c, 1);
        assert_eq!(c.step().unwrap(), 1);
        assert_eq!(c.reg(16), *want);
        assert_eq!(flags(&c), *fl, "{a:#x}-{k:#x}");
    }
}

#[test]
fn cpi_flags_keep_register() {
    let cpi = |k: u8| imm(0x3000, k);
    let mut c = cpu(&[ldi16(5), cpi(5)]);
    run(&mut c, 2);
    assert_eq!(c.reg(16), 5);
    assert_eq!(flags(&c), "000010");
    let mut c = cpu(&[ldi16(5), cpi(6)]);
    run(&mut c, 2);
    assert_eq!(c.reg(16), 5);
    assert_eq!(flags(&c), "110101");
}

#[test]
fn inc_dec_flags() {
    let inc = 0x9503u16; // INC r16
    let dec = 0x950Au16; // DEC r16
    let mut c = cpu(&[ldi16(0x7F), inc]);
    c.set_flag(flag::C, true);
    run(&mut c, 2);
    assert_eq!(c.reg(16), 0x80);
    assert!(c.flag(flag::V) && c.flag(flag::N) && !c.flag(flag::S) && !c.flag(flag::Z));
    assert!(c.flag(flag::C), "INC must not touch C");
    let mut c = cpu(&[ldi16(0xFF), inc]);
    run(&mut c, 2);
    assert_eq!(c.reg(16), 0);
    assert!(c.flag(flag::Z) && !c.flag(flag::V));
    let mut c = cpu(&[ldi16(0x80), dec]);
    run(&mut c, 2);
    assert_eq!(c.reg(16), 0x7F);
    assert!(c.flag(flag::V) && !c.flag(flag::N) && c.flag(flag::S));
    let mut c = cpu(&[ldi16(1), dec]);
    run(&mut c, 2);
    assert!(c.flag(flag::Z));
}

#[test]
fn brne_taken_and_not_taken() {
    let brne = 0xF409u16; // BRNE +1
    let mut c = cpu(&[ldi16(2), 0x950A, brne, 0x0000, 0x0000]);
    run(&mut c, 2);
    assert_eq!(c.step().unwrap(), 2);
    assert_eq!(c.pc, 4);
    let mut c = cpu(&[ldi16(1), 0x950A, brne, 0x0000]);
    run(&mut c, 2);
    assert_eq!(c.step().unwrap(), 1);
    assert_eq!(c.pc, 3);
}

#[test]
fn rjmp_cycles_and_target() {
    let mut c = cpu(&[0xC002]); // RJMP +2
    assert_eq!(c.step().unwrap(), 2);
    assert_eq!(c.pc, 3);
    let mut c = cpu(&[0x0000, 0xCFFE]); // RJMP -2 at word 1 -> word 0
    run(&mut c, 2);
    assert_eq!(c.pc, 0);
}

#[test]
fn in_out_sbi_cbi() {
    // OUT 5,r16 ; IN r17,5 ; SBI 5,3 ; CBI 5,0
    let mut c = cpu(&[ldi16(0x01), 0xB905, 0xB115, 0x9A2B, 0x9828]);
    run(&mut c, 3);
    assert_eq!(c.data[0x25], 0x01);
    assert_eq!(c.reg(17), 0x01);
    assert_eq!(c.step().unwrap(), 2);
    assert_eq!(c.data[0x25], 0x09);
    assert_eq!(c.step().unwrap(), 2);
    assert_eq!(c.data[0x25], 0x08);
}

#[test]
fn out_sreg_and_sp() {
    // OUT 0x3F,r16 ; OUT 0x3D,r16
    let mut c = cpu(&[ldi16(0x82), 0xBF0F, 0xBF0D]);
    run(&mut c, 3);
    assert_eq!(c.sreg(), 0x82);
    assert!(c.flag(flag::I) && c.flag(flag::Z));
    assert_eq!(c.sp() & 0xFF, 0x82);
}

#[test]
fn push_pop() {
    let mut c = cpu(&[ldi16(0x42), 0x930F, 0x911F]); // PUSH r16 ; POP r17
    let sp0 = c.sp();
    assert_eq!(sp0, 0x8FF);
    run(&mut c, 1);
    assert_eq!(c.step().unwrap(), 2);
    assert_eq!(c.sp(), sp0 - 1);
    assert_eq!(c.data[sp0 as usize], 0x42);
    assert_eq!(c.step().unwrap(), 2);
    assert_eq!(c.reg(17), 0x42);
    assert_eq!(c.sp(), sp0);
}

#[test]
fn rcall_ret_on_both_mcus() {
    for (cfg, call, ret, bytes) in [
        (McuConfig::atmega328p(), 3, 4, 2u16),
        (McuConfig::atmega2560(), 4, 5, 3u16),
    ] {
        let mut c = Cpu::from_config(cfg);
        c.flash[0] = 0xD002; // RCALL +2 -> word 3
        c.flash[3] = 0x9508; // RET
        let sp0 = c.sp();
        assert_eq!(c.step().unwrap(), call);
        assert_eq!(c.pc, 3);
        assert_eq!(c.sp(), sp0 - bytes);
        assert_eq!(c.step().unwrap(), ret);
        assert_eq!(c.pc, 1);
        assert_eq!(c.sp(), sp0);
    }
}

#[test]
fn unimplemented_and_illegal() {
    let mut c = cpu(&[0x940B]); // DES (AES-only, intentionally unimplemented)
    assert_eq!(c.step(), Err(CpuError::Unimplemented("DES".into())));
    assert_eq!(c.pc, 0, "pc restored on error");
    let mut c = cpu(&[0x0001]);
    assert!(matches!(
        c.step(),
        Err(CpuError::Illegal { opcode: 1, pc: 0 })
    ));
}

struct Irq(Option<u8>);
impl IoBus for Irq {
    fn pending_interrupt(&mut self) -> Option<u8> {
        self.0.take()
    }
}

#[test]
fn interrupt_hook_at_instruction_boundary() {
    let mut c = cpu(&[0x0000, 0x0000]);
    c.set_io_bus(Box::new(Irq(Some(2))));
    run(&mut c, 1); // I clear: no interrupt
    assert_eq!(c.pc, 1);
    c.set_flag(flag::I, true);
    let sp0 = c.sp();
    assert_eq!(c.step().unwrap(), 5);
    assert_eq!(c.pc, 4); // vector 2 * 2 words
    assert!(!c.flag(flag::I));
    assert_eq!(c.sp(), sp0 - 2);
}
