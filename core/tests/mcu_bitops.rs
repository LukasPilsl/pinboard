//! SBI/CBI single-bit write semantics (`IoBus::write_bit` / `Peripheral::write_bit`).
use pinboard_core::board::Board;
use pinboard_core::cpu::{Cpu, McuConfig};
use pinboard_core::mcu::gpio::Gpio;
use pinboard_core::mcu::timer16::{Chip, Timer16};
use pinboard_core::mcu::timer8::{Timer8, Variant};
use pinboard_core::mcu::{regmap_atmega2560 as m2560, regmap_atmega328p as m, Mcu, Peripheral};

fn sbi(a: u16, b: u16) -> u16 {
    0x9A00 | (a << 3) | b
}
fn cbi(a: u16, b: u16) -> u16 {
    0x9800 | (a << 3) | b
}

fn uno(prog: &[u16]) -> Mcu {
    let path = format!("{}/../boards/uno/board.toml", env!("CARGO_MANIFEST_DIR"));
    let board = Board::load(path).unwrap();
    let mut cpu = Cpu::from_config(McuConfig::atmega328p());
    cpu.flash.fill(0);
    cpu.flash[..prog.len()].copy_from_slice(prog);
    Mcu::new(
        cpu,
        vec![
            Box::new(Gpio::new(&board).unwrap()),
            Box::new(Timer8::timer0(Variant::Atmega328p)),
        ],
    )
    .unwrap()
}

fn io(a: u16) -> u16 {
    a - 0x20
}

#[test]
fn sbi_pin_toggles_only_that_bit() {
    let mut mcu = uno(&[sbi(io(m::PINB), 5)]);
    mcu.cpu.write_data(m::PORTB, 0b1001_0011);
    assert_eq!(mcu.step().unwrap(), 2);
    assert_eq!(mcu.cpu.read_data(m::PORTB), 0b1011_0011);
}

#[test]
fn cbi_pin_does_nothing() {
    let mut mcu = uno(&[cbi(io(m::PINB), 5)]);
    mcu.cpu.write_data(m::PORTB, 0b1001_0011);
    mcu.step().unwrap();
    assert_eq!(mcu.cpu.read_data(m::PORTB), 0b1001_0011);
}

#[test]
fn port_and_ddr_stay_read_modify_write() {
    let mut mcu = uno(&[
        sbi(io(m::PORTB), 2),
        cbi(io(m::PORTB), 0),
        sbi(io(m::DDRB), 7),
    ]);
    mcu.cpu.write_data(m::PORTB, 0b0000_0001);
    mcu.cpu.write_data(m::DDRB, 0b0000_0010);
    for _ in 0..3 {
        mcu.step().unwrap();
    }
    assert_eq!(mcu.cpu.read_data(m::PORTB), 0b0000_0100);
    assert_eq!(mcu.cpu.read_data(m::DDRB), 0b1000_0010);
}

#[test]
fn tifr0_sbi_clears_only_addressed_flag_cbi_nothing() {
    let mut mcu = uno(&[cbi(io(m::TIFR0), 0), sbi(io(m::TIFR0), 1)]);
    mcu.cpu.write_data(m::TCCR0B, 1);
    mcu.run_cycles(600).unwrap();
    assert_eq!(mcu.cpu.read_data(m::TIFR0), 0b111, "TOV0, OCF0A, OCF0B set");
    mcu.cpu.write_data(m::TCCR0B, 0); // stop the timer so flags stay put
    mcu.cpu.pc = 0;
    mcu.step().unwrap(); // CBI: no effect
    assert_eq!(mcu.cpu.read_data(m::TIFR0), 0b111);
    mcu.step().unwrap(); // SBI bit 1: clears OCF0A only
    assert_eq!(mcu.cpu.read_data(m::TIFR0), 0b101);
}

#[test]
fn eifr_and_pcifr_sbi_clear_only_addressed_flag() {
    let mut mcu = uno(&[
        cbi(io(m::EIFR), 0),
        sbi(io(m::EIFR), 0),
        cbi(io(m::PCIFR), 0),
        sbi(io(m::PCIFR), 2),
    ]);
    // INT0/INT1 rising edge; PCINT groups 0 and 2 (PB0 = pin 8, PD4 = pin 4).
    mcu.cpu.write_data(m::EICRA, 0b1111);
    mcu.cpu.write_data(m::PCICR, 0b101);
    mcu.cpu.write_data(m::PCMSK0, 1);
    mcu.cpu.write_data(m::PCMSK2, 1 << 4);
    mcu.cpu.pc = 100; // NOPs
    mcu.step().unwrap();
    for p in [2u8, 3, 8, 4] {
        mcu.with_pins(|b| b.set_external(p, Some(true)));
    }
    for _ in 0..4 {
        mcu.step().unwrap();
    }
    assert_eq!(mcu.cpu.read_data(m::EIFR), 3);
    assert_eq!(mcu.cpu.read_data(m::PCIFR), 0b101);
    mcu.cpu.pc = 0;
    mcu.step().unwrap();
    assert_eq!(mcu.cpu.read_data(m::EIFR), 3);
    mcu.step().unwrap();
    assert_eq!(mcu.cpu.read_data(m::EIFR), 2);
    mcu.step().unwrap();
    assert_eq!(mcu.cpu.read_data(m::PCIFR), 0b101);
    mcu.step().unwrap();
    assert_eq!(mcu.cpu.read_data(m::PCIFR), 0b001);
}

/// Timer16 alone on a chip; flash is NOPs until `run` writes a program over it.
fn timer16_mcu(chip: Chip, index: u8) -> Mcu {
    let cfg = match chip {
        Chip::Atmega328p => McuConfig::atmega328p(),
        Chip::Atmega2560 => McuConfig::atmega2560(),
    };
    let mut cpu = Cpu::from_config(cfg);
    cpu.flash.fill(0);
    let t: Box<dyn Peripheral> = Box::new(Timer16::new(chip, index).unwrap());
    Mcu::new(cpu, vec![t]).unwrap()
}

fn run(mcu: &mut Mcu, prog: &[u16]) {
    mcu.cpu.flash[..prog.len()].copy_from_slice(prog);
    mcu.cpu.pc = 0;
}

/// Raise TOV, OCFnA, OCFnB (and OCFnC and ICFn on Mega) through the timer itself, then stop it
/// so the flags stay put. `base` is the data address of TCCRnA.
fn raise_flags(mcu: &mut Mcu, base: u16, mega: bool) {
    mcu.cpu.write_data(base + 1, 1); // Normal mode, prescaler 1
    mcu.cpu.write_data(base + 8, 0x10); // OCRnA
    mcu.cpu.write_data(base + 10, 0x20); // OCRnB
    if mega {
        mcu.cpu.write_data(base + 12, 0x30); // OCRnC
    }
    mcu.run_cycles(70_000).unwrap(); // past the 16-bit wrap: TOV
    if mega {
        // CTC with ICRn as TOP (WGM 12): reaching TOP sets ICFn.
        mcu.cpu.write_data(base + 1, 0x19);
        mcu.cpu.write_data(base + 7, 0x00); // ICRnH via TEMP
        mcu.cpu.write_data(base + 6, 0x40); // ICRnL: TOP = 0x40
        mcu.run_cycles(70_000).unwrap();
    }
    mcu.cpu.write_data(base + 1, 0); // stop the timer
}

#[test]
fn uno_tifr1_sbi_clears_only_addressed_flag_cbi_nothing() {
    let mut mcu = timer16_mcu(Chip::Atmega328p, 1);
    raise_flags(&mut mcu, 0x80, false);
    let tifr = m::TIFR1;
    assert_eq!(mcu.cpu.read_data(tifr), 0b111, "TOV1, OCF1A, OCF1B set");
    run(
        &mut mcu,
        &[cbi(io(tifr), 0), sbi(io(tifr), 0), sbi(io(tifr), 1)],
    );
    mcu.step().unwrap(); // CBI: no effect
    assert_eq!(mcu.cpu.read_data(tifr), 0b111);
    mcu.step().unwrap(); // SBI bit 0: clears TOV1 only
    assert_eq!(mcu.cpu.read_data(tifr), 0b110);
    mcu.step().unwrap(); // SBI bit 1: clears OCF1A only
    assert_eq!(mcu.cpu.read_data(tifr), 0b100);
}

fn mega_tifr_bitops(n: u8, base: u16, tifr: u16) {
    let mut mcu = timer16_mcu(Chip::Atmega2560, n);
    raise_flags(&mut mcu, base, true);
    // TOV, OCFA, OCFB, OCFC (bit 3), ICF (bit 5)
    assert_eq!(mcu.cpu.read_data(tifr), 0x2F, "all five flags set");
    run(
        &mut mcu,
        &[
            cbi(io(tifr), 0),
            sbi(io(tifr), 0),
            cbi(io(tifr), 5),
            sbi(io(tifr), 3),
            sbi(io(tifr), 5),
        ],
    );
    mcu.step().unwrap(); // CBI TOV: no effect
    assert_eq!(mcu.cpu.read_data(tifr), 0x2F);
    mcu.step().unwrap(); // SBI TOV: clears TOV only
    assert_eq!(mcu.cpu.read_data(tifr), 0x2E);
    mcu.step().unwrap(); // CBI ICF: no effect
    assert_eq!(mcu.cpu.read_data(tifr), 0x2E);
    mcu.step().unwrap(); // SBI OCFC: clears OCFC only
    assert_eq!(mcu.cpu.read_data(tifr), 0x26);
    mcu.step().unwrap(); // SBI ICF: clears ICF only
    assert_eq!(mcu.cpu.read_data(tifr), 0x06);
}

#[test]
fn mega_tifr3_sbi_clears_only_addressed_flag_cbi_nothing() {
    mega_tifr_bitops(3, 0x90, m2560::TIFR3);
}

#[test]
fn mega_tifr4_sbi_clears_only_addressed_flag_cbi_nothing() {
    mega_tifr_bitops(4, 0xA0, m2560::TIFR4);
}

#[test]
fn mega_tifr5_sbi_clears_only_addressed_flag_cbi_nothing() {
    mega_tifr_bitops(5, 0x120, m2560::TIFR5);
}
