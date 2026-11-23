//! Logic and shift group tests. Expected flags are "SVNZC" bit strings (1 = set).
//! Oracle: avr8js `instruction.spec.ts` (LSR, ROR, SWAP cases) and the AVR
//! Instruction Set Manual for the rest.
use pinboard_core::cpu::{flag, Cpu, McuConfig};

fn cpu(words: &[u16]) -> Cpu {
    let mut c = Cpu::from_config(McuConfig::atmega328p());
    c.flash[..words.len()].copy_from_slice(words);
    c
}

/// Flags S, V, N, Z, C as a "SVNZC" string of 0/1.
fn svnzc(c: &Cpu) -> String {
    [flag::S, flag::V, flag::N, flag::Z, flag::C]
        .iter()
        .map(|f| if c.flag(*f) { '1' } else { '0' })
        .collect()
}

/// LDI Rd, k (Rd in 16..=31).
fn ldi(d: u8, k: u8) -> u16 {
    0xE000 | ((k as u16 & 0xF0) << 4) | (((d as u16) - 16) << 4) | (k as u16 & 0xF)
}

/// Two-register form: base | r4 at bit 9 | d at bits 4..8 | r3..0.
fn op_rd(base: u16, d: u8, r: u8) -> u16 {
    base | ((r as u16 & 0x10) << 5) | ((d as u16 & 0x1F) << 4) | (r as u16 & 0xF)
}

/// Register-immediate form (ANDI/ORI): base | K high nibble | Rd-16 | K low nibble.
fn op_imm(base: u16, d: u8, k: u8) -> u16 {
    base | ((k as u16 & 0xF0) << 4) | (((d as u16) - 16) << 4) | (k as u16 & 0xF)
}

/// One-register form: base (includes the fixed low nibble) | d at bits 4..8.
fn op_one(base: u16, d: u8) -> u16 {
    base | ((d as u16 & 0x1F) << 4)
}

const AND: u16 = 0x2000;
const EOR: u16 = 0x2400;
const OR: u16 = 0x2800;
const ADD: u16 = 0x0C00;
const ANDI: u16 = 0x7000;
const ORI: u16 = 0x6000;
const COM: u16 = 0x9400;
const ASR: u16 = 0x9405;
const LSR: u16 = 0x9406;
const ROR: u16 = 0x9407;
const SWAP: u16 = 0x9402;

/// Run `[LDI r16,a; LDI r17,b; op r16,r17]` with SREG preset to `sreg`.
/// Returns the CPU and the cycles of the op.
fn binop(op: u16, a: u8, b: u8, sreg: u8) -> (Cpu, u32) {
    let mut c = cpu(&[ldi(16, a), ldi(17, b), op]);
    c.set_sreg(sreg);
    c.step().unwrap();
    c.step().unwrap();
    let cycles = c.step().unwrap();
    (c, cycles)
}

/// Run `[LDI r16,a; op]` (one-register ops and ANDI/ORI) with SREG preset.
fn unop(op: u16, a: u8, sreg: u8) -> (Cpu, u32) {
    let mut c = cpu(&[ldi(16, a), op]);
    c.set_sreg(sreg);
    c.step().unwrap();
    let cycles = c.step().unwrap();
    (c, cycles)
}

#[test]
fn and_flags() {
    // (a, b, result, SVNZC). Preset SREG = S|V|N|Z|C: V must clear, C must stay.
    let cases: &[(u8, u8, u8, &str)] = &[
        (0xF0, 0x0F, 0x00, "00011"),
        (0xFF, 0x80, 0x80, "10101"),
        (0x7F, 0xFF, 0x7F, "00001"),
        (0x80, 0x7F, 0x00, "00011"),
        (0xFF, 0xFF, 0xFF, "10101"),
        (0x00, 0xFF, 0x00, "00011"),
    ];
    for (a, b, want, fl) in cases {
        let (c, cycles) = binop(op_rd(AND, 16, 17), *a, *b, 0x1F);
        assert_eq!(cycles, 1);
        assert_eq!(c.reg(16), *want, "{a:#x}&{b:#x}");
        assert_eq!(svnzc(&c), *fl, "{a:#x}&{b:#x}");
    }
}

#[test]
fn and_with_same_register_is_tst() {
    // TST r16 is AND r16,r16: value unchanged, flags from the value.
    let (c, cycles) = unop(op_rd(AND, 16, 16), 0x80, 0x00);
    assert_eq!(cycles, 1);
    assert_eq!(c.reg(16), 0x80);
    assert_eq!(svnzc(&c), "10100");
    let (c, _) = unop(op_rd(AND, 16, 16), 0x00, 0x1F);
    assert_eq!(c.reg(16), 0x00);
    assert_eq!(svnzc(&c), "00011");
}

#[test]
fn or_flags() {
    let cases: &[(u8, u8, u8, &str)] = &[
        (0x00, 0x00, 0x00, "00011"),
        (0x80, 0x01, 0x81, "10101"),
        (0x7F, 0x00, 0x7F, "00001"),
        (0x0F, 0xF0, 0xFF, "10101"),
        (0xFF, 0x00, 0xFF, "10101"),
        (0x00, 0x80, 0x80, "10101"),
    ];
    for (a, b, want, fl) in cases {
        let (c, cycles) = binop(op_rd(OR, 16, 17), *a, *b, 0x1F);
        assert_eq!(cycles, 1);
        assert_eq!(c.reg(16), *want, "{a:#x}|{b:#x}");
        assert_eq!(svnzc(&c), *fl, "{a:#x}|{b:#x}");
    }
}

#[test]
fn eor_flags() {
    let cases: &[(u8, u8, u8, &str)] = &[
        (0xFF, 0xFF, 0x00, "00011"),
        (0x80, 0x7F, 0xFF, "10101"),
        (0x55, 0xAA, 0xFF, "10101"),
        (0x7F, 0x7F, 0x00, "00011"),
        (0x00, 0x80, 0x80, "10101"),
    ];
    for (a, b, want, fl) in cases {
        let (c, cycles) = binop(op_rd(EOR, 16, 17), *a, *b, 0x1F);
        assert_eq!(cycles, 1);
        assert_eq!(c.reg(16), *want, "{a:#x}^{b:#x}");
        assert_eq!(svnzc(&c), *fl, "{a:#x}^{b:#x}");
    }
}

#[test]
fn eor_same_register_is_clr() {
    // CLR r16 is EOR r16,r16: zero result, Z set, V and N cleared, C preserved.
    let (c, cycles) = unop(op_rd(EOR, 16, 16), 0xAB, 0x09);
    assert_eq!(cycles, 1);
    assert_eq!(c.reg(16), 0x00);
    assert_eq!(svnzc(&c), "00011");
    let (c, _) = unop(op_rd(EOR, 16, 16), 0xFF, 0x00);
    assert_eq!(c.reg(16), 0x00);
    assert_eq!(svnzc(&c), "00010");
}

#[test]
fn andi_flags() {
    let cases: &[(u8, u8, u8, &str)] = &[
        (0xFF, 0x0F, 0x0F, "00001"),
        (0x80, 0xF0, 0x80, "10101"),
        (0x7F, 0x80, 0x00, "00011"),
        (0x00, 0xFF, 0x00, "00011"),
        (0xFF, 0xFF, 0xFF, "10101"),
    ];
    for (a, k, want, fl) in cases {
        let (c, cycles) = unop(op_imm(ANDI, 16, *k), *a, 0x1F);
        assert_eq!(cycles, 1);
        assert_eq!(c.reg(16), *want, "{a:#x}&{k:#x}");
        assert_eq!(svnzc(&c), *fl, "{a:#x}&{k:#x}");
    }
}

#[test]
fn andi_high_register() {
    // ANDI r31, 0xF0 on 0xAB -> 0xA0
    let mut c = cpu(&[ldi(31, 0xAB), op_imm(ANDI, 31, 0xF0)]);
    c.step().unwrap();
    assert_eq!(c.step().unwrap(), 1);
    assert_eq!(c.reg(31), 0xA0);
}

#[test]
fn ori_flags() {
    let cases: &[(u8, u8, u8, &str)] = &[
        (0x00, 0x00, 0x00, "00011"),
        (0x7F, 0x80, 0xFF, "10101"),
        (0x0F, 0xF0, 0xFF, "10101"),
        (0x80, 0x00, 0x80, "10101"),
        (0x00, 0x7F, 0x7F, "00001"),
    ];
    for (a, k, want, fl) in cases {
        let (c, cycles) = unop(op_imm(ORI, 16, *k), *a, 0x1F);
        assert_eq!(cycles, 1);
        assert_eq!(c.reg(16), *want, "{a:#x}|{k:#x}");
        assert_eq!(svnzc(&c), *fl, "{a:#x}|{k:#x}");
    }
}

#[test]
fn com_flags() {
    // COM: C always set, V cleared, N/Z/S from result.
    let cases: &[(u8, u8, &str)] = &[
        (0x00, 0xFF, "10101"),
        (0xFF, 0x00, "00011"),
        (0x80, 0x7F, "00001"),
        (0x7F, 0x80, "10101"),
        (0x0F, 0xF0, "10101"),
    ];
    for (a, want, fl) in cases {
        // Preset V set and C clear to check COM overrides both.
        let (c, cycles) = unop(op_one(COM, 16), *a, 0x08);
        assert_eq!(cycles, 1);
        assert_eq!(c.reg(16), *want, "~{a:#x}");
        assert_eq!(svnzc(&c), *fl, "~{a:#x}");
    }
}

#[test]
fn lsr_flags_avr8js_case() {
    // avr8js spec: LSR r7 with r7 = 0x45 -> 0x22, SREG = S|V|C.
    let mut c = cpu(&[op_one(LSR, 7)]);
    c.data[7] = 0x45;
    assert_eq!(c.step().unwrap(), 1);
    assert_eq!(c.pc, 1);
    assert_eq!(c.cycles, 1);
    assert_eq!(c.reg(7), 0x22);
    assert_eq!(c.sreg(), 0x10 | 0x08 | 0x01);
}

#[test]
fn lsr_flags() {
    let cases: &[(u8, u8, &str)] = &[
        (0x45, 0x22, "11001"),
        (0x01, 0x00, "11011"),
        (0x00, 0x00, "00010"),
        (0xFF, 0x7F, "11001"),
        (0x80, 0x40, "00000"),
        (0x02, 0x01, "00000"),
    ];
    for (a, want, fl) in cases {
        let (c, cycles) = unop(op_one(LSR, 16), *a, 0xE0);
        assert_eq!(cycles, 1);
        assert_eq!(c.reg(16), *want, "{a:#x}>>1");
        assert_eq!(svnzc(&c), *fl, "{a:#x}>>1");
        assert_eq!(c.sreg() & 0xE0, 0xE0, "LSR must not touch I/T/H");
    }
}

#[test]
fn asr_flags() {
    let cases: &[(u8, u8, &str)] = &[
        (0x80, 0xC0, "01100"),
        (0xFF, 0xFF, "10101"),
        (0x01, 0x00, "11011"),
        (0x7F, 0x3F, "11001"),
        (0x81, 0xC0, "10101"),
        (0x00, 0x00, "00010"),
        (0x02, 0x01, "00000"),
    ];
    for (a, want, fl) in cases {
        let (c, cycles) = unop(op_one(ASR, 16), *a, 0x00);
        assert_eq!(cycles, 1);
        assert_eq!(c.reg(16), *want, "asr {a:#x}");
        assert_eq!(svnzc(&c), *fl, "asr {a:#x}");
    }
}

#[test]
fn ror_flags_avr8js_case() {
    // avr8js spec: ROR r0 with r0 = 0x11 (C clear) -> 0x08, SREG = S|V|C.
    let mut c = cpu(&[op_one(ROR, 0)]);
    c.data[0] = 0x11;
    assert_eq!(c.step().unwrap(), 1);
    assert_eq!(c.cycles, 1);
    assert_eq!(c.reg(0), 0x08);
    assert_eq!(c.sreg(), 0x10 | 0x08 | 0x01);
}

#[test]
fn ror_flags() {
    // (r16, C in, result, SVNZC)
    let cases: &[(u8, u8, u8, &str)] = &[
        (0x11, 0, 0x08, "11001"),
        (0x00, 1, 0x80, "01100"),
        (0x01, 1, 0x80, "10101"),
        (0x01, 0, 0x00, "11011"),
        (0xFF, 1, 0xFF, "10101"),
        (0x80, 0, 0x40, "00000"),
    ];
    for (a, cin, want, fl) in cases {
        let (c, cycles) = unop(op_one(ROR, 16), *a, if *cin == 1 { 0x01 } else { 0x00 });
        assert_eq!(cycles, 1);
        assert_eq!(c.reg(16), *want, "ror {a:#x} c={cin}");
        assert_eq!(svnzc(&c), *fl, "ror {a:#x} c={cin}");
    }
}

#[test]
fn swap_nibbles_no_flags() {
    // avr8js spec: SWAP r1 with r1 = 0xA5 -> 0x5A.
    let mut c = cpu(&[op_one(SWAP, 1)]);
    c.data[1] = 0xA5;
    assert_eq!(c.step().unwrap(), 1);
    assert_eq!(c.cycles, 1);
    assert_eq!(c.reg(1), 0x5A);
    let cases: &[(u8, u8)] = &[
        (0x00, 0x00),
        (0xFF, 0xFF),
        (0x80, 0x08),
        (0x01, 0x10),
        (0x7F, 0xF7),
    ];
    for (a, want) in cases {
        let (c, cycles) = unop(op_one(SWAP, 16), *a, 0x1F);
        assert_eq!(cycles, 1);
        assert_eq!(c.reg(16), *want, "swap {a:#x}");
        assert_eq!(c.sreg(), 0x1F, "SWAP must not change SREG");
    }
}

#[test]
fn lsl_alias_is_add_same_register() {
    // LSL r16 is ADD r16,r16.
    let (c, cycles) = unop(op_rd(ADD, 16, 16), 0x80, 0x00);
    assert_eq!(cycles, 1);
    assert_eq!(c.reg(16), 0x00);
    assert!(c.flag(flag::C) && c.flag(flag::Z));
    let (c, _) = unop(op_rd(ADD, 16, 16), 0x40, 0x00);
    assert_eq!(c.reg(16), 0x80);
    assert!(!c.flag(flag::C) && c.flag(flag::N) && !c.flag(flag::Z));
}

#[test]
fn rol_alias_is_adc_same_register() {
    // ROL r16 is ADC r16,r16: rotate left through carry. Opcode 0x1F00.
    const ADC: u16 = 0x1C00;
    // 0x80 with C=0: result 0x00, C out = bit 7 of input.
    let (c, cycles) = unop(op_rd(ADC, 16, 16), 0x80, 0x00);
    assert_eq!(cycles, 1);
    assert_eq!(c.reg(16), 0x00);
    assert_eq!(svnzc(&c), "11011");
    // 0x40 with C=1: result 0x81, C out = 0, N=1, V=1, S=0.
    let (c, _) = unop(op_rd(ADC, 16, 16), 0x40, 0x01);
    assert_eq!(c.reg(16), 0x81);
    assert_eq!(svnzc(&c), "01100");
    // 0x00 with C=0: result 0x00, Z=1 only.
    let (c, _) = unop(op_rd(ADC, 16, 16), 0x00, 0x00);
    assert_eq!(c.reg(16), 0x00);
    assert_eq!(svnzc(&c), "00010");
}

#[test]
fn all_operands_do_not_panic() {
    // Every operand combination runs and the one-cycle ops cost 1 cycle.
    for d in 0..32u8 {
        for r in 0..32u8 {
            for base in [AND, OR, EOR] {
                let (_, cycles) = binop(op_rd(base, d, r), 0x5A, 0xC3, 0x00);
                assert_eq!(cycles, 1);
            }
        }
        for base in [COM, ASR, LSR, ROR, SWAP] {
            let (_, cycles) = unop(op_one(base, d), 0xA5, 0x00);
            assert_eq!(cycles, 1);
        }
    }
    for d in 16..32u8 {
        for k in 0..=255u8 {
            for base in [ANDI, ORI] {
                let (_, cycles) = unop(op_imm(base, d, k), 0xA5, 0x00);
                assert_eq!(cycles, 1);
            }
        }
    }
}
