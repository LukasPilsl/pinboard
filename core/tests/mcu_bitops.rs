//! SBI/CBI single-bit write semantics (`IoBus::write_bit` / `Peripheral::write_bit`).
use pinboard_core::board::Board;
use pinboard_core::cpu::{Cpu, McuConfig};
use pinboard_core::mcu::gpio::Gpio;
use pinboard_core::mcu::timer8::{Timer8, Variant};
use pinboard_core::mcu::{regmap_atmega328p as m, Mcu};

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
