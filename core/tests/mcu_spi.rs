//! SPI peripheral through `Mcu`: exact transfer cycles, SPIF/WCOL semantics, device exchange,
//! interrupts and slave mode.

use pinboard_core::cpu::{flag, Cpu, McuConfig};
use pinboard_core::mcu::regmap_atmega328p::{SPCR, SPDR, SPSR, VEC_SPI_STC};
use pinboard_core::mcu::spi::{Spi, SpiBus, SpiDevice};
use pinboard_core::mcu::Mcu;
use std::cell::RefCell;
use std::rc::Rc;

const SPIE: u8 = 0x80;
const SPE: u8 = 0x40;
const MSTR: u8 = 0x10;
const CPOL: u8 = 0x08;
const CPHA: u8 = 0x04;
const SPIF: u8 = 0x80;
const WCOL: u8 = 0x40;

const STS_R16: u16 = 0x9300; // sts k, r16 (two words)

/// `ldi r16, k`
fn ldi16(k: u8) -> u16 {
    0xE000 | ((u16::from(k) & 0xF0) << 4) | (u16::from(k) & 0x0F)
}

/// Device that answers every byte with its bitwise complement and logs what it saw.
#[derive(Default)]
struct Echo {
    log: Rc<RefCell<Vec<u8>>>,
    modes: Rc<RefCell<Vec<(bool, bool)>>>,
}

impl SpiDevice for Echo {
    fn transfer(&mut self, mosi: u8) -> u8 {
        self.log.borrow_mut().push(mosi);
        !mosi
    }
    fn set_mode(&mut self, cpol: bool, cpha: bool) {
        self.modes.borrow_mut().push((cpol, cpha));
    }
}

struct Rig {
    mcu: Mcu,
    bus: SpiBus,
    log: Rc<RefCell<Vec<u8>>>,
    modes: Rc<RefCell<Vec<(bool, bool)>>>,
}

fn rig(words: &[u16]) -> Rig {
    let bus = SpiBus::new();
    let echo = Echo::default();
    let (log, modes) = (echo.log.clone(), echo.modes.clone());
    bus.attach(Box::new(echo));
    let mut cpu = Cpu::from_config(McuConfig::atmega328p());
    cpu.flash.iter_mut().for_each(|w| *w = 0x0000); // NOP padding
    cpu.flash[..words.len()].copy_from_slice(words);
    let mcu = Mcu::new(cpu, vec![Box::new(Spi::new(bus.clone(), VEC_SPI_STC))]).unwrap();
    Rig {
        mcu,
        bus,
        log,
        modes,
    }
}

/// Program: `ldi r16, value; sts SPDR, r16`, then NOPs (zero flash). The STS is the
/// transfer start; its cycles are not counted, each following NOP counts one cycle.
fn spdr_write_program(value: u8) -> Vec<u16> {
    vec![ldi16(value), STS_R16, SPDR]
}

/// Configure SPCR (and SPI2X) before the program runs.
fn configure(rig: &mut Rig, spcr: u8, spi2x: bool) {
    rig.mcu.cpu.write_data(SPCR, spcr);
    if spi2x {
        rig.mcu.cpu.write_data(SPSR, 0x01);
    }
}

/// Run `ldi` + `sts SPDR` and return the number of NOP cycles until the device sees the byte
/// (completion). Uses the device log, so it does not depend on SPIE or on SPSR reads.
fn cycles_to_complete(rig: &mut Rig, limit: u32) -> u32 {
    rig.mcu.step().unwrap(); // ldi
    rig.mcu.step().unwrap(); // sts SPDR: transfer starts at its end
    let before = rig.log.borrow().len();
    let mut n = 0;
    while rig.log.borrow().len() == before {
        rig.mcu.step().unwrap();
        n += 1;
        assert!(
            n <= limit,
            "transfer did not complete within {limit} cycles"
        );
    }
    n
}

#[test]
fn master_transfer_takes_8_times_divider_cycles() {
    // (SPR1:0, SPI2X, divider) per datasheet Table 19-5.
    let cases = [
        (0b00, false, 4),
        (0b01, false, 16),
        (0b10, false, 64),
        (0b11, false, 128),
        (0b00, true, 2),
        (0b01, true, 8),
        (0b10, true, 32),
        (0b11, true, 64),
    ];
    for (spr, spi2x, div) in cases {
        let mut r = rig(&spdr_write_program(0x5A));
        configure(&mut r, SPE | MSTR | SPIE | spr, spi2x);
        let n = cycles_to_complete(&mut r, 1024);
        assert_eq!(n, 8 * div, "spr={spr:02b} spi2x={spi2x}");
        assert_eq!(r.log.borrow().as_slice(), &[0x5A], "device saw one byte");
    }
}

#[test]
fn spif_set_at_completion_and_cleared_by_spsr_then_spdr() {
    let mut r = rig(&spdr_write_program(0x3C));
    configure(&mut r, SPE | MSTR, false); // div 4: 32 cycles
    let _ = cycles_to_complete(&mut r, 64);
    let sr = r.mcu.cpu.read_data(SPSR);
    assert_eq!(sr & SPIF, SPIF);
    // Device answer is available in SPDR.
    assert_eq!(r.mcu.cpu.read_data(SPDR), !0x3C);
    // Flag clear requires SPSR read followed by SPDR access.
    assert_eq!(
        r.mcu.cpu.read_data(SPSR) & SPIF,
        0,
        "SPDR read cleared SPIF"
    );
}

#[test]
fn spdr_access_without_spsr_read_keeps_spif() {
    let mut r = rig(&spdr_write_program(0x11));
    configure(&mut r, SPE | MSTR, false);
    let _ = cycles_to_complete(&mut r, 64);
    let _ = r.mcu.cpu.read_data(SPDR);
    assert_eq!(r.mcu.cpu.read_data(SPSR) & SPIF, SPIF);
}

#[test]
fn write_during_transfer_sets_wcol_and_does_not_restart() {
    let mut r = rig(&spdr_write_program(0x01));
    configure(&mut r, SPE | MSTR, false);
    r.mcu.step().unwrap(); // ldi
    r.mcu.step().unwrap(); // sts: transfer starts
    for _ in 0..10 {
        r.mcu.step().unwrap();
    }
    r.mcu.cpu.write_data(SPDR, 0x02); // collision
    assert_eq!(r.mcu.cpu.read_data(SPSR) & WCOL, WCOL);
    for _ in 0..30 {
        r.mcu.step().unwrap();
    }
    assert_eq!(
        r.log.borrow().as_slice(),
        &[0x01],
        "collided write not sent"
    );
    assert_eq!(r.mcu.cpu.read_data(SPSR) & SPIF, SPIF);
    // Reading SPSR (WCOL set) then SPDR clears WCOL and SPIF.
    let _ = r.mcu.cpu.read_data(SPDR);
    assert_eq!(r.mcu.cpu.read_data(SPSR) & (SPIF | WCOL), 0);
}

#[test]
fn interrupt_only_when_spie_set_and_isr_clears_spif() {
    // SPIE clear: flag set, no vector pending.
    let mut r = rig(&spdr_write_program(0x77));
    configure(&mut r, SPE | MSTR, false);
    let _ = cycles_to_complete(&mut r, 64);
    assert!(!r.mcu.with_irq(|i| i.is_pending(VEC_SPI_STC)));

    // SPIE set and I flag: CPU takes the vector, which clears SPIF.
    let mut r = rig(&spdr_write_program(0x77));
    configure(&mut r, SPE | MSTR | SPIE, false);
    r.mcu.cpu.set_flag(flag::I, true);
    let _ = cycles_to_complete(&mut r, 64);
    assert!(
        r.mcu.with_irq(|i| i.is_pending(VEC_SPI_STC)),
        "SPIE set: vector pending"
    );
    assert_eq!(r.mcu.cpu.read_data(SPSR) & SPIF, SPIF);
    r.mcu.step().unwrap(); // interrupt entry
    assert_eq!(r.mcu.cpu.pc, u32::from(VEC_SPI_STC) * 2, "vector taken");
    assert_eq!(
        r.mcu.cpu.read_data(SPSR) & SPIF,
        0,
        "ISR entry cleared SPIF"
    );
}

#[test]
fn spi_mode_bits_are_passed_to_device() {
    let mut r = rig(&spdr_write_program(0x00));
    configure(&mut r, SPE | MSTR | CPOL | CPHA, false);
    let _ = cycles_to_complete(&mut r, 64);
    assert_eq!(r.modes.borrow().as_slice(), &[(true, true)]);
}

#[test]
fn no_device_gives_ff() {
    let mut r = rig(&spdr_write_program(0x00));
    r.bus.detach();
    configure(&mut r, SPE | MSTR, false);
    r.mcu.step().unwrap();
    r.mcu.step().unwrap();
    r.mcu.run_cycles(32).unwrap(); // div 4: one byte
    assert_eq!(r.mcu.cpu.read_data(SPSR) & SPIF, SPIF);
    assert_eq!(r.mcu.cpu.read_data(SPDR), 0xFF);
}

#[test]
fn spi_disabled_does_not_transfer() {
    let mut r = rig(&spdr_write_program(0x42));
    configure(&mut r, MSTR, false); // SPE clear
    r.mcu.step().unwrap();
    r.mcu.step().unwrap();
    for _ in 0..64 {
        r.mcu.step().unwrap();
    }
    assert!(r.log.borrow().is_empty());
    assert_eq!(r.mcu.cpu.read_data(SPSR) & SPIF, 0);
}

#[test]
fn slave_mode_host_push_sets_spif_and_returns_spdr() {
    let mut r = rig(&[]);
    configure(&mut r, SPE, false); // slave
    r.mcu.cpu.write_data(SPDR, 0x3C); // byte the slave will shift out
    assert_eq!(r.bus.push_slave(0x81), 0x3C, "MISO is the slave's SPDR");
    r.mcu.step().unwrap(); // tick takes the byte
    assert_eq!(r.mcu.cpu.read_data(SPSR) & SPIF, SPIF);
    assert_eq!(r.mcu.cpu.read_data(SPDR), 0x81, "received byte in SPDR");
    assert!(
        r.log.borrow().is_empty(),
        "no master transfer in slave mode"
    );
}

#[test]
fn slave_push_ignored_when_not_slave() {
    let mut r = rig(&[]);
    configure(&mut r, SPE | MSTR, false);
    assert_eq!(r.bus.push_slave(0x12), 0xFF);
    r.mcu.step().unwrap();
    assert_eq!(r.mcu.cpu.read_data(SPSR) & SPIF, 0);
}

#[test]
fn arbitrary_register_values_never_panic() {
    let mut r = rig(&[]);
    for spcr in 0..=255u8 {
        for spsr in [0x00u8, 0x01, 0xFF] {
            r.mcu.cpu.write_data(SPCR, spcr);
            r.mcu.cpu.write_data(SPSR, spsr);
            r.mcu.cpu.write_data(SPDR, spcr ^ spsr);
            r.mcu.run_cycles(300).unwrap();
            let _ = r.mcu.cpu.read_data(SPSR);
            let _ = r.mcu.cpu.read_data(SPDR);
            r.bus.push_slave(spcr);
            r.mcu.run_cycles(2).unwrap();
        }
    }
}
