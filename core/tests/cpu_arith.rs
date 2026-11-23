use pinboard_core::cpu::{decode, flag, Cpu, Group, McuConfig};

fn cpu() -> Cpu {
    Cpu::from_config(McuConfig::atmega328p())
}

/// Flags as a "HSVNZC" string of 0/1 (the order of the avr8js SREG_* bits, minus I and T).
fn flags(c: &Cpu) -> String {
    [flag::H, flag::S, flag::V, flag::N, flag::Z, flag::C]
        .iter()
        .map(|f| if c.flag(*f) { '1' } else { '0' })
        .collect()
}

/// Run one single-word instruction at word 0 and return its cycle count.
fn exec(c: &mut Cpu, op: u16) -> u32 {
    c.pc = 0;
    c.flash[0] = op;
    c.step().unwrap()
}

/// Two-register form: base | r9 | d<<4 | r3..0.
fn rr(base: u16, d: u8, r: u8) -> u16 {
    base | ((r as u16 & 0x10) << 5) | ((d as u16 & 0x1F) << 4) | (r as u16 & 0xF)
}
fn add(d: u8, r: u8) -> u16 {
    rr(0x0C00, d, r)
}
fn adc(d: u8, r: u8) -> u16 {
    rr(0x1C00, d, r)
}
fn sub(d: u8, r: u8) -> u16 {
    rr(0x1800, d, r)
}
fn sbc(d: u8, r: u8) -> u16 {
    rr(0x0800, d, r)
}
fn cp(d: u8, r: u8) -> u16 {
    rr(0x1400, d, r)
}
fn cpc(d: u8, r: u8) -> u16 {
    rr(0x0400, d, r)
}
fn mul(d: u8, r: u8) -> u16 {
    rr(0x9C00, d, r)
}

/// Immediate form with Rd in 16..=31: base | K high nibble | (d-16) | K low nibble.
fn reg_imm(base: u16, d: u8, k: u8) -> u16 {
    base | ((k as u16 & 0xF0) << 4) | (((d as u16) - 16) << 4) | (k as u16 & 0xF)
}
fn sbci(d: u8, k: u8) -> u16 {
    reg_imm(0x4000, d, k)
}
fn subi(d: u8, k: u8) -> u16 {
    reg_imm(0x5000, d, k)
}

/// Word-pair immediate form: Rd in {24, 26, 28, 30}, K in 0..=63.
fn word_imm(base: u16, d: u8, k: u8) -> u16 {
    base | ((k as u16 & 0x30) << 2) | ((((d as u16) - 24) / 2) << 4) | (k as u16 & 0xF)
}
fn adiw(d: u8, k: u8) -> u16 {
    word_imm(0x9600, d, k)
}
fn sbiw(d: u8, k: u8) -> u16 {
    word_imm(0x9700, d, k)
}

/// One-register form: NEG Rd = 0x9401 | d<<4.
fn neg(d: u8) -> u16 {
    0x9401 | ((d as u16) << 4)
}

/// Reference for ADC/ADD (`carry` in), independent of the executor's bit formulas.
/// Returns (result, flags "HSVNZC").
fn ref_add(a: u8, b: u8, carry: u8) -> (u8, String) {
    let sum = a as u16 + b as u16 + carry as u16;
    let res = sum as u8;
    let h = (a & 0xF) as u16 + (b & 0xF) as u16 + carry as u16 > 0xF;
    let c = sum > 0xFF;
    let signed = a as i8 as i16 + b as i8 as i16 + carry as i16;
    let v = !(-128..=127).contains(&signed);
    let n = res & 0x80 != 0;
    let z = res == 0;
    (res, fmt(h, n ^ v, v, n, z, c))
}

/// Reference for SUB/SBC/CP/CPC. `keep_z` is true for SBC/CPC (Z only cleared).
fn ref_sub(a: u8, b: u8, carry: u8, prev_z: bool, keep_z: bool) -> (u8, String) {
    let diff = a as i16 - b as i16 - carry as i16;
    let res = diff as u8;
    let h = (a & 0xF) < (b & 0xF) + carry;
    let c = diff < 0;
    let signed = a as i8 as i16 - b as i8 as i16 - carry as i16;
    let v = !(-128..=127).contains(&signed);
    let n = res & 0x80 != 0;
    let z = if keep_z { prev_z && res == 0 } else { res == 0 };
    (res, fmt(h, n ^ v, v, n, z, c))
}

fn fmt(h: bool, s: bool, v: bool, n: bool, z: bool, c: bool) -> String {
    [h, s, v, n, z, c]
        .iter()
        .map(|b| if *b { '1' } else { '0' })
        .collect()
}

#[test]
fn adc_avr8js_cases() {
    // ADC r0, r1 with carry in: 10 + 20 + 1 = 31
    let mut c = cpu();
    c.set_reg(0, 10);
    c.set_reg(1, 20);
    c.set_flag(flag::C, true);
    assert_eq!(exec(&mut c, adc(0, 1)), 1);
    assert_eq!(c.reg(0), 31);
    assert_eq!(flags(&c), "000000");

    // ADC r0, r1 with carry in and overflow: 10 + 245 + 1 = 256 -> 0
    let mut c = cpu();
    c.set_reg(0, 10);
    c.set_reg(1, 245);
    c.set_flag(flag::C, true);
    assert_eq!(exec(&mut c, adc(0, 1)), 1);
    assert_eq!(c.reg(0), 0);
    assert_eq!(flags(&c), "100011");
}

#[test]
fn sub_avr8js_cases_follow_manual() {
    // SUB r0, r1: 0 - 10 = 0xF6. avr8js's spec omits H here, but borrow from bit 3
    // (0 - 0xA in the low nibble) sets H per the AVR manual.
    let mut c = cpu();
    c.set_reg(0, 0);
    c.set_reg(1, 10);
    assert_eq!(exec(&mut c, sub(0, 1)), 1);
    assert_eq!(c.reg(0), 246);
    assert_eq!(flags(&c), "110101");
}

#[test]
fn sbc_avr8js_cases() {
    // SBC r0, r1 with carry in: 0 - 10 - 1 = 0xF5
    let mut c = cpu();
    c.set_reg(0, 0);
    c.set_reg(1, 10);
    c.set_flag(flag::C, true);
    assert_eq!(exec(&mut c, sbc(0, 1)), 1);
    assert_eq!(c.reg(0), 245);
    assert_eq!(flags(&c), "110101");
}

#[test]
fn sbci_avr8js_case() {
    // SBCI r23, 3 with r23 = 3 and carry in: 3 - 3 - 1 = 0xFF, I kept as-is
    let mut c = cpu();
    c.set_reg(23, 3);
    c.set_flag(flag::I, true);
    c.set_flag(flag::C, true);
    assert_eq!(exec(&mut c, sbci(23, 3)), 1);
    assert_eq!(c.reg(23), 0xFF);
    assert_eq!(flags(&c), "110101");
    assert!(c.flag(flag::I));
}

#[test]
fn cpc_avr8js_cases() {
    // CPC r27, r18 with 1, 1, no carry, Z clear: result 0 but Z is never set by CPC
    let mut c = cpu();
    c.set_reg(18, 1);
    c.set_reg(27, 1);
    assert_eq!(exec(&mut c, cpc(27, 18)), 1);
    assert_eq!(flags(&c), "000000");

    // CPC r24, r1 with carry in: 0 - 0 - 1 = 0xFF, I kept, Z stays clear
    let mut c = cpu();
    c.set_reg(1, 0);
    c.set_reg(24, 0);
    c.set_flag(flag::I, true);
    c.set_flag(flag::C, true);
    assert_eq!(exec(&mut c, cpc(24, 1)), 1);
    assert_eq!(flags(&c), "110101");
}

#[test]
fn neg_cases() {
    // (input, result, flags "HSVNZC")
    let cases: &[(u8, u8, &str)] = &[
        (0x00, 0x00, "000010"),
        (0x80, 0x80, "001101"),
        (0x7F, 0x81, "110101"),
        (0x01, 0xFF, "110101"),
        // avr8js expects H clear here; the manual gives H = R3 | Rd3 = 1.
        (0x56, 0xAA, "110101"),
    ];
    for (a, want, fl) in cases {
        let mut c = cpu();
        c.set_reg(20, *a);
        assert_eq!(exec(&mut c, neg(20)), 1);
        assert_eq!(c.reg(20), *want, "neg {a:#x}");
        assert_eq!(flags(&c), *fl, "neg {a:#x}");
    }
}

#[test]
fn mul_family_writes_r1_r0_and_flags() {
    // MUL r5, r6: 100 * 5 = 500
    let mut c = cpu();
    c.set_reg(5, 100);
    c.set_reg(6, 5);
    assert_eq!(exec(&mut c, mul(5, 6)), 2);
    assert_eq!(c.reg_pair(0), 500);
    assert_eq!(flags(&c), "000000");

    // MUL r5, r6: 200 * 200 = 40000 (C from bit 15)
    let mut c = cpu();
    c.set_reg(5, 200);
    c.set_reg(6, 200);
    assert_eq!(exec(&mut c, mul(5, 6)), 2);
    assert_eq!(c.reg_pair(0), 40000);
    assert_eq!(flags(&c), "000001");

    // MUL r0, r1 with a zero product sets Z and leaves the other flags alone
    let mut c = cpu();
    c.set_reg(0, 0);
    c.set_reg(1, 9);
    c.set_sreg(0x3C); // H, S, V, N set
    assert_eq!(exec(&mut c, mul(0, 1)), 2);
    assert_eq!(c.reg_pair(0), 0);
    assert_eq!(c.sreg(), 0x3E); // only Z added

    // Operands are read before R1:R0 is written: MUL r0, r1 with 3 * 4
    let mut c = cpu();
    c.set_reg(0, 3);
    c.set_reg(1, 4);
    assert_eq!(exec(&mut c, mul(0, 1)), 2);
    assert_eq!(c.reg_pair(0), 12);
}

#[test]
fn muls_mulsu_signed_products() {
    // MULS r18, r19: -5 * 100 = -500
    let muls = |d: u8, r: u8| 0x0200 | (((d - 16) as u16) << 4) | ((r - 16) as u16);
    let mut c = cpu();
    c.set_reg(18, -5i8 as u8);
    c.set_reg(19, 100);
    assert_eq!(exec(&mut c, muls(18, 19)), 2);
    assert_eq!(c.reg_pair(0) as i16, -500);
    assert_eq!(flags(&c), "000001");

    // MULSU r16, r17: -5 * 200 = -1000
    let mulsu = |d: u8, r: u8| 0x0300 | (((d - 16) as u16) << 4) | ((r - 16) as u16);
    let mut c = cpu();
    c.set_reg(16, -5i8 as u8);
    c.set_reg(17, 200);
    assert_eq!(exec(&mut c, mulsu(16, 17)), 2);
    assert_eq!(c.reg_pair(0) as i16, -1000);
    assert_eq!(flags(&c), "000001");

    // Edge: -128 * 255 = -32640 (0x8080)
    let mut c = cpu();
    c.set_reg(16, 0x80);
    c.set_reg(17, 0xFF);
    assert_eq!(exec(&mut c, mulsu(16, 17)), 2);
    assert_eq!(c.reg_pair(0), 0x8080);
    assert_eq!(flags(&c), "000001");
}

#[test]
fn fmul_family_shift_and_carry() {
    let fmul = |d: u8, r: u8| 0x0308 | (((d - 16) as u16) << 4) | ((r - 16) as u16);
    let fmuls = |d: u8, r: u8| 0x0380 | (((d - 16) as u16) << 4) | ((r - 16) as u16);
    let fmulsu = |d: u8, r: u8| 0x0388 | (((d - 16) as u16) << 4) | ((r - 16) as u16);

    // FMUL 0x40 * 0x40 = 0x1000 -> shifted 0x2000, C = bit15 of product = 0
    let mut c = cpu();
    c.set_reg(16, 0x40);
    c.set_reg(17, 0x40);
    assert_eq!(exec(&mut c, fmul(16, 17)), 2);
    assert_eq!(c.reg_pair(0), 0x2000);
    assert_eq!(flags(&c), "000000");

    // FMUL 0xFF * 0xFF = 0xFE01 -> shifted 0xFC02 (truncated), C = 1
    let mut c = cpu();
    c.set_reg(16, 0xFF);
    c.set_reg(17, 0xFF);
    assert_eq!(exec(&mut c, fmul(16, 17)), 2);
    assert_eq!(c.reg_pair(0), 0xFC02);
    assert_eq!(flags(&c), "000001");

    // FMUL with zero product sets Z
    let mut c = cpu();
    c.set_reg(16, 0);
    c.set_reg(17, 0x7F);
    assert_eq!(exec(&mut c, fmul(16, 17)), 2);
    assert_eq!(c.reg_pair(0), 0);
    assert_eq!(flags(&c), "000010");

    // FMULS -128 * -128 = 16384 (0x4000) -> 0x8000, C = 0
    let mut c = cpu();
    c.set_reg(16, 0x80);
    c.set_reg(17, 0x80);
    assert_eq!(exec(&mut c, fmuls(16, 17)), 2);
    assert_eq!(c.reg_pair(0), 0x8000);
    assert_eq!(flags(&c), "000000");

    // FMULS -128 * 1 = -128 (0xFF80) -> 0xFF00, C = 1
    let mut c = cpu();
    c.set_reg(16, 0x80);
    c.set_reg(17, 0x01);
    assert_eq!(exec(&mut c, fmuls(16, 17)), 2);
    assert_eq!(c.reg_pair(0), 0xFF00);
    assert_eq!(flags(&c), "000001");

    // FMULSU -128 * 255 = -32640 (0x8080) -> 0x0100 (truncated), C = 1
    let mut c = cpu();
    c.set_reg(16, 0x80);
    c.set_reg(17, 0xFF);
    assert_eq!(exec(&mut c, fmulsu(16, 17)), 2);
    assert_eq!(c.reg_pair(0), 0x0100);
    assert_eq!(flags(&c), "000001");

    // FMULSU 127 * 0 = 0 sets Z
    let mut c = cpu();
    c.set_reg(16, 0x7F);
    c.set_reg(17, 0x00);
    assert_eq!(exec(&mut c, fmulsu(16, 17)), 2);
    assert_eq!(flags(&c), "000010");
}

#[test]
fn adiw_sbiw_word_flags_and_cycles() {
    // ADIW r25:r24 with K = 0 on zero: Z only
    let mut c = cpu();
    assert_eq!(exec(&mut c, adiw(24, 0)), 2);
    assert_eq!(c.pc, 1);
    assert_eq!(flags(&c), "000010");

    // 0x7FFF + 1 = 0x8000: V and N, S = N^V = 0
    let mut c = cpu();
    c.set_reg_pair(24, 0x7FFF);
    assert_eq!(exec(&mut c, adiw(24, 1)), 2);
    assert_eq!(c.reg_pair(24), 0x8000);
    assert_eq!(flags(&c), "001100");

    // 0xFFFF + 1 = 0: C and Z, V clear
    let mut c = cpu();
    c.set_reg_pair(24, 0xFFFF);
    exec(&mut c, adiw(24, 1));
    assert_eq!(c.reg_pair(24), 0);
    assert_eq!(flags(&c), "000011");

    // 0xFFFF + 63 = 0x003E: carry, no overflow
    let mut c = cpu();
    c.set_reg_pair(24, 0xFFFF);
    exec(&mut c, adiw(24, 63));
    assert_eq!(c.reg_pair(24), 0x003E);
    assert_eq!(flags(&c), "000001");

    // H is untouched by ADIW
    let mut c = cpu();
    c.set_reg_pair(26, 0x0001);
    c.set_flag(flag::H, true);
    exec(&mut c, adiw(26, 1));
    assert!(c.flag(flag::H));

    // SBIW r25:r24 with 0x8000 - 1 = 0x7FFF: V set (neg - pos overflow)
    let mut c = cpu();
    c.set_reg_pair(24, 0x8000);
    assert_eq!(exec(&mut c, sbiw(24, 1)), 2);
    assert_eq!(c.reg_pair(24), 0x7FFF);
    assert_eq!(flags(&c), "011000");

    // SBIW 0 - 1 = 0xFFFF: borrow, N and S
    let mut c = cpu();
    exec(&mut c, sbiw(24, 1));
    assert_eq!(c.reg_pair(24), 0xFFFF);
    assert_eq!(flags(&c), "010101");

    // SBIW 0x0000 - 0 = 0: Z only
    let mut c = cpu();
    exec(&mut c, sbiw(30, 0));
    assert_eq!(flags(&c), "000010");
}

/// Exhaustive reference checks over the 8-bit ALU ops with all operand pairs.
#[test]
fn alu_exhaustive_against_reference() {
    let mut c = cpu();
    for a in 0..=255u8 {
        for b in 0..=255u8 {
            for carry in [0u8, 1] {
                // ADC
                c.set_reg(16, a);
                c.set_reg(17, b);
                c.set_flag(flag::C, carry == 1);
                exec(&mut c, adc(16, 17));
                let (res, fl) = ref_add(a, b, carry);
                assert_eq!(c.reg(16), res, "adc {a:#x} {b:#x} c{carry}");
                assert_eq!(flags(&c), fl, "adc {a:#x} {b:#x} c{carry}");

                // ADD (carry-in ignored)
                c.set_reg(16, a);
                c.set_reg(17, b);
                exec(&mut c, add(16, 17));
                let (res, fl) = ref_add(a, b, 0);
                assert_eq!(c.reg(16), res, "add {a:#x} {b:#x}");
                assert_eq!(flags(&c), fl, "add {a:#x} {b:#x}");

                // SUB, CP
                c.set_reg(16, a);
                c.set_reg(17, b);
                exec(&mut c, sub(16, 17));
                let (res, fl) = ref_sub(a, b, 0, false, false);
                assert_eq!(c.reg(16), res, "sub {a:#x} {b:#x}");
                assert_eq!(flags(&c), fl, "sub {a:#x} {b:#x}");

                c.set_reg(16, a);
                c.set_reg(17, b);
                exec(&mut c, cp(16, 17));
                assert_eq!(c.reg(16), a, "cp keeps Rd");
                assert_eq!(flags(&c), fl, "cp {a:#x} {b:#x}");

                // SBC, CPC with carry in and both prior Z values
                for prev_z in [false, true] {
                    c.set_reg(16, a);
                    c.set_reg(17, b);
                    c.set_flag(flag::C, carry == 1);
                    c.set_flag(flag::Z, prev_z);
                    exec(&mut c, sbc(16, 17));
                    let (res, fl) = ref_sub(a, b, carry, prev_z, true);
                    assert_eq!(c.reg(16), res, "sbc {a:#x} {b:#x} c{carry} z{prev_z}");
                    assert_eq!(flags(&c), fl, "sbc {a:#x} {b:#x} c{carry} z{prev_z}");

                    c.set_reg(16, a);
                    c.set_reg(17, b);
                    c.set_flag(flag::C, carry == 1);
                    c.set_flag(flag::Z, prev_z);
                    exec(&mut c, cpc(16, 17));
                    assert_eq!(c.reg(16), a, "cpc keeps Rd");
                    assert_eq!(flags(&c), fl, "cpc {a:#x} {b:#x} c{carry} z{prev_z}");
                }
            }
        }
    }
}

/// SBCI and SUBI use the same flag rules as the register forms, with K as the operand.
#[test]
fn immediate_forms_edge_values() {
    for a in [0x00u8, 0x7F, 0x80, 0xFF] {
        for k in [0x00u8, 0x01, 0x7F, 0x80, 0xFF] {
            for carry in [false, true] {
                let mut c = cpu();
                c.set_reg(20, a);
                c.set_flag(flag::C, carry);
                exec(&mut c, sbci(20, k));
                let (res, fl) = ref_sub(a, k, carry as u8, false, true);
                assert_eq!(c.reg(20), res, "sbci {a:#x} {k:#x} c{carry}");
                assert_eq!(flags(&c), fl, "sbci {a:#x} {k:#x} c{carry}");

                let mut c = cpu();
                c.set_reg(20, a);
                exec(&mut c, subi(20, k));
                let (res, fl) = ref_sub(a, k, 0, false, false);
                assert_eq!(c.reg(20), res, "subi {a:#x} {k:#x}");
                assert_eq!(flags(&c), fl, "subi {a:#x} {k:#x}");
            }
        }
    }
}

/// ADIW/SBIW against a 16-bit reference, across edge values and K in {0, 1, 63}.
#[test]
fn word_ops_against_reference() {
    let edges: [u16; 9] = [
        0x0000, 0x007F, 0x0080, 0x00FF, 0x7FC0, 0x7FFF, 0x8000, 0xFF80, 0xFFFF,
    ];
    for &a in &edges {
        for k in [0u8, 1, 63] {
            let mut c = cpu();
            c.set_reg_pair(30, a);
            assert_eq!(exec(&mut c, adiw(30, k)), 2);
            let sum = a as u32 + k as u32;
            let res = sum as u16;
            let signed = a as i16 as i32 + k as i32;
            let v = !(-32768..=32767).contains(&signed);
            let n = res & 0x8000 != 0;
            let fl = fmt(false, n ^ v, v, n, res == 0, sum > 0xFFFF);
            assert_eq!(c.reg_pair(30), res, "adiw {a:#x} {k}");
            assert_eq!(flags(&c), fl, "adiw {a:#x} {k}");

            let mut c = cpu();
            c.set_reg_pair(30, a);
            assert_eq!(exec(&mut c, sbiw(30, k)), 2);
            let diff = a as i32 - k as i32;
            let res = diff as u16;
            let signed = a as i16 as i32 - k as i32;
            let v = !(-32768..=32767).contains(&signed);
            let n = res & 0x8000 != 0;
            let fl = fmt(false, n ^ v, v, n, res == 0, diff < 0);
            assert_eq!(c.reg_pair(30), res, "sbiw {a:#x} {k}");
            assert_eq!(flags(&c), fl, "sbiw {a:#x} {k}");
        }
    }
}

/// Every opcode the decoder places in the arith group must execute without panicking,
/// for any register contents (including 0x80 and 0xFF).
#[test]
fn arith_group_never_panics() {
    let mut c = cpu();
    let fills = [0x00u8, 0x7F, 0x80, 0xFF];
    for op in 0..=u16::MAX {
        if decode(op, 0).group() != Group::Arith {
            continue;
        }
        for &fill in &fills {
            for r in 0..32u8 {
                c.set_reg(r, fill ^ r);
            }
            c.set_sreg(fill);
            c.pc = 0;
            c.flash[0] = op;
            c.flash[1] = 0;
            let _ = c.step();
        }
    }
}
