use pinboard_core::cpu::{Cpu, CpuError, IoBus, McuConfig, RAMPZ};
use std::cell::RefCell;
use std::rc::Rc;

fn cpu_on(cfg: McuConfig, words: &[u16]) -> Cpu {
    let mut c = Cpu::from_config(cfg);
    c.flash[..words.len()].copy_from_slice(words);
    c
}

fn cpu(words: &[u16]) -> Cpu {
    cpu_on(McuConfig::atmega328p(), words)
}

fn mega(words: &[u16]) -> Cpu {
    cpu_on(McuConfig::atmega2560(), words)
}

/// Encode a register operand into an opcode base: `base | Rd << 4`.
fn at(base: u16, r: u8) -> u16 {
    base | (r as u16) << 4
}

/// LDD/STD with displacement: base 0x8000 (LDD) or 0x8200 (STD), `y` selects Y over Z.
fn disp(base: u16, r: u8, y: bool, q: u8) -> u16 {
    let q = q as u16;
    base | ((q & 0x20) << 8) | ((q & 0x18) << 7) | (q & 7) | ((y as u16) << 3) | ((r as u16) << 4)
}

fn movw(d: u8, r: u8) -> u16 {
    0x0100 | ((d as u16 / 2) << 4) | (r as u16 / 2)
}

// LD opcodes (destination in Rd).
const LD_X: u16 = 0x900C;
const LD_X_INC: u16 = 0x900D;
const LD_DEC_X: u16 = 0x900E;
const LD_Y_INC: u16 = 0x9009;
const LD_DEC_Y: u16 = 0x900A;
const LD_Z_INC: u16 = 0x9001;
const LD_DEC_Z: u16 = 0x9002;
// ST opcodes (source in Rr).
const ST_X: u16 = 0x920C;
const ST_X_INC: u16 = 0x920D;
const ST_DEC_X: u16 = 0x920E;
const ST_DEC_Y: u16 = 0x920A;
const ST_Z_INC: u16 = 0x9201;
const ST_DEC_Z: u16 = 0x9202;

const LPM_R0: u16 = 0x95C8;
const ELPM_R0: u16 = 0x95D8;
const LPM_Z: u16 = 0x9004;
const LPM_Z_INC: u16 = 0x9005;
const ELPM_Z_INC: u16 = 0x9007;

const LDS: u16 = 0x9000;
const STS: u16 = 0x9200;

const XCH: u16 = 0x9204;
const LAS: u16 = 0x9205;
const LAC: u16 = 0x9206;
const LAT: u16 = 0x9207;

#[test]
fn movw_copies_register_pairs() {
    let mut c = cpu(&[movw(24, 30)]);
    c.set_reg_pair(30, 0x1234);
    assert_eq!(c.step().unwrap(), 1);
    assert_eq!(c.reg(24), 0x34);
    assert_eq!(c.reg(25), 0x12);
    assert_eq!(c.reg_pair(30), 0x1234);
    assert_eq!(c.pc, 1);
}

#[test]
fn ld_x_post_increment_updates_pair() {
    let mut c = cpu(&[at(LD_X_INC, 16)]);
    c.set_reg_pair(26, 0x0120);
    c.write_data(0x0120, 0x5A);
    assert_eq!(c.step().unwrap(), 2);
    assert_eq!(c.reg(16), 0x5A);
    assert_eq!(c.reg(26), 0x21); // X low = R26
    assert_eq!(c.reg(27), 0x01); // X high = R27
    assert_eq!(c.pc, 1);
}

#[test]
fn ld_x_pre_decrement_updates_pair() {
    let mut c = cpu(&[at(LD_DEC_X, 16)]);
    c.set_reg_pair(26, 0x0121);
    c.write_data(0x0120, 0x6B);
    assert_eq!(c.step().unwrap(), 2);
    assert_eq!(c.reg(16), 0x6B);
    assert_eq!(c.reg_pair(26), 0x0120);
}

#[test]
fn ld_plain_leaves_pointer_alone() {
    // LD Rd, Z is LDD Rd, Z+0.
    let mut c = cpu(&[disp(0x8000, 16, false, 0)]);
    c.set_reg_pair(30, 0x0130);
    c.write_data(0x0130, 0x77);
    assert_eq!(c.step().unwrap(), 2);
    assert_eq!(c.reg(16), 0x77);
    assert_eq!(c.reg_pair(30), 0x0130);
}

#[test]
fn ld_y_and_z_pointer_modes() {
    let mut c = cpu(&[
        at(LD_Y_INC, 16),
        at(LD_DEC_Y, 17),
        at(LD_Z_INC, 18),
        at(LD_DEC_Z, 19),
    ]);
    c.set_reg_pair(28, 0x0200);
    c.set_reg_pair(30, 0x0300);
    c.write_data(0x0200, 0x11);
    c.write_data(0x0300, 0x33);
    c.step().unwrap(); // LD r16, Y+ reads 0x0200, Y -> 0x0201
    assert_eq!(c.reg(16), 0x11);
    assert_eq!(c.reg_pair(28), 0x0201);
    c.step().unwrap(); // LD r17, -Y: Y -> 0x0200, reads 0x0200
    assert_eq!(c.reg(17), 0x11);
    assert_eq!(c.reg_pair(28), 0x0200);
    c.step().unwrap(); // LD r18, Z+ reads 0x0300, Z -> 0x0301
    assert_eq!(c.reg(18), 0x33);
    assert_eq!(c.reg_pair(30), 0x0301);
    c.step().unwrap(); // LD r19, -Z: Z -> 0x0300, reads 0x0300
    assert_eq!(c.reg(19), 0x33);
    assert_eq!(c.reg_pair(30), 0x0300);
}

#[test]
fn st_pointer_modes_write_and_update() {
    let mut c = cpu(&[at(ST_X_INC, 17), at(ST_DEC_Y, 18), at(ST_Z_INC, 19)]);
    c.set_reg_pair(26, 0x0120);
    c.set_reg(17, 0xA1);
    c.set_reg_pair(28, 0x0141);
    c.set_reg(18, 0xB2);
    c.set_reg_pair(30, 0x0150);
    c.set_reg(19, 0xC3);
    for _ in 0..3 {
        assert_eq!(c.step().unwrap(), 2);
    }
    assert_eq!(c.read_data(0x0120), 0xA1);
    assert_eq!(c.reg_pair(26), 0x0121);
    assert_eq!(c.read_data(0x0140), 0xB2);
    assert_eq!(c.reg_pair(28), 0x0140);
    assert_eq!(c.read_data(0x0150), 0xC3);
    assert_eq!(c.reg_pair(30), 0x0151);
}

#[test]
fn st_dec_z_stores_at_decremented_address() {
    let mut c = cpu(&[at(ST_DEC_Z, 20)]);
    c.set_reg_pair(30, 0x0161);
    c.set_reg(20, 0xD4);
    c.step().unwrap();
    assert_eq!(c.read_data(0x0160), 0xD4);
    assert_eq!(c.reg_pair(30), 0x0160);
}

#[test]
fn st_dec_x_stores_at_decremented_address() {
    let mut c = cpu(&[at(ST_DEC_X, 21)]);
    c.set_reg_pair(26, 0x0121);
    c.set_reg(21, 0x5E);
    c.step().unwrap();
    assert_eq!(c.read_data(0x0120), 0x5E);
    assert_eq!(c.reg_pair(26), 0x0120);
}

#[test]
fn ldd_std_displacement_keeps_pointer() {
    let mut c = cpu(&[disp(0x8000, 16, true, 5), disp(0x8200, 17, false, 63)]);
    c.set_reg_pair(28, 0x0200); // Y
    c.set_reg_pair(30, 0x0200); // Z
    c.write_data(0x0205, 0x3C);
    c.set_reg(17, 0x9E);
    assert_eq!(c.step().unwrap(), 2); // LDD r16, Y+5
    assert_eq!(c.reg(16), 0x3C);
    assert_eq!(c.reg_pair(28), 0x0200);
    assert_eq!(c.step().unwrap(), 2); // STD Z+63, r17
    assert_eq!(c.read_data(0x023F), 0x9E);
    assert_eq!(c.reg_pair(30), 0x0200);
}

#[test]
fn ldd_displacement_wraps_16_bit() {
    let mut c = cpu(&[disp(0x8000, 16, false, 1)]);
    c.set_reg_pair(30, 0xFFFF);
    c.write_data(0x0000, 0x42);
    c.step().unwrap();
    assert_eq!(c.reg(16), 0x42);
}

#[test]
fn lds_sts_take_two_words_and_advance_pc() {
    let mut c = cpu(&[at(LDS, 16), 0x0150, at(STS, 17), 0x0151]);
    c.write_data(0x0150, 0x77);
    c.set_reg(17, 0x33);
    assert_eq!(c.step().unwrap(), 2);
    assert_eq!(c.reg(16), 0x77);
    assert_eq!(c.pc, 2);
    assert_eq!(c.step().unwrap(), 2);
    assert_eq!(c.read_data(0x0151), 0x33);
    assert_eq!(c.pc, 4);
}

#[test]
fn pointer_register_as_load_target() {
    // LD r26, X+: the loaded value wins over the post-incremented low byte.
    let mut c = cpu(&[at(LD_X_INC, 26)]);
    c.set_reg_pair(26, 0x0120);
    c.write_data(0x0120, 0x40);
    c.step().unwrap();
    assert_eq!(c.reg(26), 0x40);
    assert_eq!(c.reg(27), 0x01);

    // LD r26, -X: pointer is pre-decremented to 0x0120, value 0x99 lands in R26.
    let mut c = cpu(&[at(LD_DEC_X, 26)]);
    c.set_reg_pair(26, 0x0121);
    c.write_data(0x0120, 0x99);
    c.step().unwrap();
    assert_eq!(c.reg(26), 0x99);
    assert_eq!(c.reg(27), 0x01);
}

#[test]
fn pointer_register_as_store_source() {
    // ST X+, r26 stores the value of R26 from before the increment.
    let mut c = cpu(&[at(ST_X_INC, 26)]);
    c.set_reg_pair(26, 0x0130);
    c.step().unwrap();
    assert_eq!(c.read_data(0x0130), 0x30);
    assert_eq!(c.reg_pair(26), 0x0131);

    // ST -X, r26 stores the original R26 value at the decremented address.
    let mut c = cpu(&[at(ST_DEC_X, 26)]);
    c.set_reg_pair(26, 0x0121);
    c.step().unwrap();
    assert_eq!(c.read_data(0x0120), 0x21);
    assert_eq!(c.reg_pair(26), 0x0120);
}

#[test]
fn register_file_is_part_of_data_space() {
    // ST X, r20 with X = 0x0010 writes R16 through the data space.
    let mut c = cpu(&[at(ST_X, 20)]);
    c.set_reg_pair(26, 0x0010);
    c.set_reg(20, 0xEE);
    c.step().unwrap();
    assert_eq!(c.reg(16), 0xEE);
}

#[test]
fn out_of_range_pointer_does_not_panic() {
    // 328P data space is 0x900 bytes; 0xFFFF and 0x0000 wrap are out of range.
    let mut c = cpu(&[at(LD_X_INC, 16), at(ST_DEC_X, 17), at(LD_DEC_Z, 18)]);
    c.set_reg_pair(26, 0xFFFF);
    c.set_reg(17, 0x55);
    c.set_reg_pair(30, 0x0000);
    c.set_reg(16, 0xAA);
    c.step().unwrap(); // reads 0xFFFF (out of range, 0), X wraps to 0x0000
    assert_eq!(c.reg(16), 0);
    assert_eq!(c.reg_pair(26), 0x0000);
    c.step().unwrap(); // X -> 0xFFFF, writes out of range (ignored)
    assert_eq!(c.reg_pair(26), 0xFFFF);
    c.step().unwrap(); // Z -> 0xFFFF, reads out of range
    assert_eq!(c.reg_pair(30), 0xFFFF);
    assert_eq!(c.reg(18), 0);
}

#[test]
fn lds_sts_out_of_range_does_not_panic() {
    let mut c = cpu(&[at(LDS, 16), 0xFFFF, at(STS, 16), 0xFFFF]);
    c.set_reg(16, 0x12);
    c.step().unwrap();
    assert_eq!(c.reg(16), 0);
    c.step().unwrap();
    assert_eq!(c.pc, 4);
}

#[test]
fn lpm_reads_byte_selected_by_z_bit0() {
    // Word 0x10 = 0xBEEF: byte address 0x20 = 0xEF, byte address 0x21 = 0xBE.
    let mut c = cpu(&[LPM_R0, at(LPM_Z, 17)]);
    c.flash[0x10] = 0xBEEF;
    c.set_reg_pair(30, 0x0020);
    assert_eq!(c.step().unwrap(), 3);
    assert_eq!(c.reg(0), 0xEF);
    assert_eq!(c.reg_pair(30), 0x0020);
    c.set_reg_pair(30, 0x0021);
    assert_eq!(c.step().unwrap(), 3);
    assert_eq!(c.reg(17), 0xBE);
    assert_eq!(c.reg_pair(30), 0x0021);
}

#[test]
fn lpm_post_increment_steps_bytes() {
    let mut c = cpu(&[at(LPM_Z_INC, 20), at(LPM_Z_INC, 20), at(LPM_Z_INC, 20)]);
    c.flash[0x10] = 0xBEEF;
    c.flash[0x11] = 0xCAFE;
    c.set_reg_pair(30, 0x0020);
    c.step().unwrap();
    assert_eq!(c.reg(20), 0xEF);
    assert_eq!(c.reg_pair(30), 0x0021);
    c.step().unwrap();
    assert_eq!(c.reg(20), 0xBE);
    assert_eq!(c.reg_pair(30), 0x0022);
    c.step().unwrap();
    assert_eq!(c.reg(20), 0xFE);
    assert_eq!(c.reg_pair(30), 0x0023);
}

#[test]
fn lpm_wraps_pointer_at_flash_size() {
    // 328P flash is 0x8000 bytes; Z = 0xFFFF maps to byte 0x7FFF, the high byte of word 0x3FFF.
    let mut c = cpu(&[at(LPM_Z_INC, 20)]);
    c.flash[0x3FFF] = 0xAB00;
    c.set_reg_pair(30, 0xFFFF);
    c.step().unwrap();
    assert_eq!(c.reg(20), 0xAB);
    assert_eq!(c.reg_pair(30), 0x0000);
}

#[test]
fn elpm_uses_rampz_on_mega() {
    // Byte 0x10004 = word 0x8002 low byte.
    let mut c = mega(&[at(ELPM_Z_INC, 18)]);
    c.flash[0x8002] = 0x1234;
    c.write_data(RAMPZ, 1);
    c.set_reg_pair(30, 0x0004);
    assert_eq!(c.step().unwrap(), 3);
    assert_eq!(c.reg(18), 0x34);
    assert_eq!(c.reg_pair(30), 0x0005);
    assert_eq!(c.read_data(RAMPZ), 1);
}

#[test]
fn elpm_post_increment_carries_into_rampz() {
    // RAMPZ:Z = 0x00FFFF is read first: byte 0xFFFF = high byte of word 0x7FFF.
    let mut c = mega(&[at(ELPM_Z_INC, 18)]);
    c.flash[0x7FFF] = 0xAA00;
    c.set_reg_pair(30, 0xFFFF);
    c.step().unwrap();
    assert_eq!(c.reg(18), 0xAA);
    assert_eq!(c.reg_pair(30), 0x0000);
    assert_eq!(c.read_data(RAMPZ), 1);
}

#[test]
fn elpm_r0_and_lpm_ignores_rampz() {
    let mut c = mega(&[ELPM_R0, LPM_R0]);
    c.flash[0x10] = 0xBEEF;
    c.write_data(RAMPZ, 1);
    c.set_reg_pair(30, 0x0020);
    c.step().unwrap(); // ELPM r0: byte 0x10020 -> word 0x8010, erased flash reads 0xFF
    assert_eq!(c.reg(0), 0xFF);
    c.step().unwrap(); // LPM r0: byte 0x20 -> 0xEF, RAMPZ not used
    assert_eq!(c.reg(0), 0xEF);
}

#[test]
fn atomic_xch_las_lac_lat_illegal_both_boards() {
    // XMEGA-only: reserved on ATmega328P and ATmega2560. Rd=16 via at().
    for op in [at(XCH, 16), at(LAS, 16), at(LAC, 16), at(LAT, 16)] {
        for mut c in [cpu(&[op]), mega(&[op])] {
            c.set_reg_pair(30, 0x0120);
            c.set_reg(16, 0x0F);
            c.write_data(0x0120, 0xF0);
            assert_eq!(
                c.step().unwrap_err(),
                CpuError::Illegal { opcode: op, pc: 0 },
                "opcode {op:#06X}"
            );
            assert_eq!(c.pc, 0, "PC restored");
            assert_eq!(c.read_data(0x0120), 0xF0, "memory untouched");
            assert_eq!(c.reg(16), 0x0F, "Rd untouched");
        }
    }
}

#[test]
fn elpm_illegal_on_uno() {
    // ATmega328P has no ELPM: ELPM r0 (0x95D8), ELPM Rd,Z (0x9006), ELPM Rd,Z+ (0x9007).
    for op in [ELPM_R0, 0x9006, ELPM_Z_INC] {
        let mut c = cpu(&[op]);
        c.set_reg_pair(30, 0x0010);
        assert!(
            matches!(c.step().unwrap_err(), CpuError::Illegal { .. }),
            "opcode {op:#06X}"
        );
        assert_eq!(c.pc, 0, "PC restored");
    }
}

#[test]
fn every_data_access_goes_through_io_bus() {
    #[derive(Clone)]
    struct Rec(Rc<RefCell<Vec<String>>>);
    impl IoBus for Rec {
        fn read(&mut self, addr: u16, stored: u8) -> u8 {
            self.0.borrow_mut().push(format!("r{addr:x}"));
            stored
        }
        fn write(&mut self, addr: u16, value: u8, _stored: u8) -> u8 {
            self.0.borrow_mut().push(format!("w{addr:x}"));
            value
        }
    }
    let log = Rc::new(RefCell::new(Vec::new()));
    let mut c = cpu(&[
        at(LDS, 16),
        0x0030,
        at(STS, 16),
        0x0031,
        at(LD_X, 17),
        at(ST_X_INC, 17),
    ]);
    c.set_reg_pair(26, 0x0032);
    c.set_io_bus(Box::new(Rec(log.clone())));
    for _ in 0..4 {
        c.step().unwrap();
    }
    assert_eq!(*log.borrow(), vec!["r30", "w31", "r32", "w32"]);
}

#[test]
fn elpm_rampz_goes_through_io_bus() {
    #[derive(Clone)]
    struct Rec(Rc<RefCell<Vec<String>>>);
    impl IoBus for Rec {
        fn read(&mut self, addr: u16, stored: u8) -> u8 {
            self.0.borrow_mut().push(format!("r{addr:x}"));
            stored
        }
        fn write(&mut self, addr: u16, value: u8, _stored: u8) -> u8 {
            self.0.borrow_mut().push(format!("w{addr:x}"));
            value
        }
    }
    let log = Rc::new(RefCell::new(Vec::new()));
    let mut c = mega(&[at(ELPM_Z_INC, 18)]);
    c.write_data(RAMPZ, 0);
    c.set_reg_pair(30, 0xFFFF);
    c.set_io_bus(Box::new(Rec(log.clone())));
    c.step().unwrap();
    assert_eq!(*log.borrow(), vec!["r5b", "w5b"]);
}
