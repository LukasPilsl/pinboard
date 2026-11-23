//! TWI (I2C) master through `Mcu`: datasheet status sequences against a mock device, NACKs,
//! exact bit timing and interrupts.

use pinboard_core::cpu::{Cpu, McuConfig};
use pinboard_core::mcu::regmap_atmega328p::{TWBR, TWCR, TWDR, TWSR, VEC_TWI};
use pinboard_core::mcu::twi::{I2cDevice, Twi, TwiBus};
use pinboard_core::mcu::Mcu;
use std::cell::RefCell;
use std::rc::Rc;

const TWINT: u8 = 0x80;
const TWEA: u8 = 0x40;
const TWSTA: u8 = 0x20;
const TWSTO: u8 = 0x10;
const TWEN: u8 = 0x04;
const TWIE: u8 = 0x01;

const STS_R16: u16 = 0x9300; // sts k, r16 (two words)

/// `ldi r16, k`
fn ldi16(k: u8) -> u16 {
    0xE000 | ((u16::from(k) & 0xF0) << 4) | (u16::from(k) & 0x0F)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ev {
    Start(bool),
    Write(u8),
    Read(bool),
    Stop,
}

type Log = Rc<RefCell<Vec<Ev>>>;

struct Mock {
    addr: u8,
    ack: bool,
    reply: u8,
    log: Log,
}

impl I2cDevice for Mock {
    fn address(&self) -> u8 {
        self.addr
    }
    fn write(&mut self, byte: u8) -> bool {
        self.log.borrow_mut().push(Ev::Write(byte));
        self.ack
    }
    fn read(&mut self, last: bool) -> u8 {
        self.log.borrow_mut().push(Ev::Read(last));
        self.reply
    }
    fn start(&mut self, read: bool) {
        self.log.borrow_mut().push(Ev::Start(read));
    }
    fn stop(&mut self) {
        self.log.borrow_mut().push(Ev::Stop);
    }
}

/// Address 0x50 device that ACKs writes and answers reads with 0x9E.
fn eeprom(log: &Log) -> Box<dyn I2cDevice> {
    Box::new(Mock {
        addr: 0x50,
        ack: true,
        reply: 0x9E,
        log: log.clone(),
    })
}

struct Rig {
    mcu: Mcu,
    log: Log,
}

fn rig_with(words: &[u16], devices: Vec<Box<dyn I2cDevice>>) -> Rig {
    let log: Log = Rc::default();
    let bus = TwiBus::new();
    for d in devices {
        bus.attach(d);
    }
    let mut cpu = Cpu::from_config(McuConfig::atmega328p());
    cpu.flash.iter_mut().for_each(|w| *w = 0x0000); // NOP padding
    cpu.flash[..words.len()].copy_from_slice(words);
    let mcu = Mcu::new(cpu, vec![Box::new(Twi::new(bus, VEC_TWI))]).unwrap();
    Rig { mcu, log }
}

fn rig() -> Rig {
    let log: Log = Rc::default();
    let devices = vec![eeprom(&log)];
    let mut r = rig_with(&[], devices);
    r.log = log;
    r
}

/// Write TWDR (if given) and TWCR from the harness, then step until TWINT is set.
/// Returns the TWSR status bits.
fn drive(r: &mut Rig, twdr: Option<u8>, twcr: u8) -> u8 {
    if let Some(d) = twdr {
        r.mcu.cpu.write_data(TWDR, d);
    }
    r.mcu.cpu.write_data(TWCR, twcr);
    let mut n = 0;
    while r.mcu.cpu.read_data(TWCR) & TWINT == 0 {
        r.mcu.step().unwrap();
        n += 1;
        assert!(n < 10_000, "operation did not finish");
    }
    r.mcu.cpu.read_data(TWSR) & 0xF8
}

/// Write a STOP command and run long enough for it to finish (TWINT stays clear).
fn stop(r: &mut Rig) {
    r.mcu.cpu.write_data(TWCR, TWINT | TWSTO | TWEN);
    r.mcu.run_cycles(1000).unwrap();
    assert_eq!(
        r.mcu.cpu.read_data(TWCR) & (TWINT | TWSTO),
        0,
        "STOP done, no TWINT"
    );
    assert_eq!(r.mcu.cpu.read_data(TWSR) & 0xF8, 0xF8);
}

fn configure_bitrate(r: &mut Rig, twbr: u8, twps: u8) {
    r.mcu.cpu.write_data(TWBR, twbr);
    r.mcu.cpu.write_data(TWSR, twps);
}

#[test]
fn start_and_byte_timing_exact_at_100khz() {
    // TWBR=72, prescaler 1: SCL = 16 MHz / (16 + 2*72) = 100 kHz, 160 cycles per bit.
    // START = 160 cycles; SLA+W = 9 bits = 1440 cycles.
    let sla_w = 0xA0; // address 0x50 << 1 | write
    let start_cr = TWINT | TWSTA | TWEN; // 0xA4
    let send_cr = TWINT | TWEN; // 0x84
    let mut words = vec![ldi16(start_cr), STS_R16, TWCR];
    words.extend(std::iter::repeat_n(0x0000, 160)); // NOPs: START time
    words.extend([ldi16(sla_w), STS_R16, TWDR]);
    words.extend([ldi16(send_cr), STS_R16, TWCR]);
    let log: Log = Rc::default();
    let mut r = rig_with(&words, vec![eeprom(&log)]);
    r.log = log.clone();
    configure_bitrate(&mut r, 72, 0);

    // START issued by the STS at cycle 1..3 (LDI 1 cycle, STS 2): completes 160 cycles later.
    r.mcu.run_cycles(162).unwrap();
    assert_eq!(r.mcu.cpu.cycles, 162);
    assert_eq!(
        r.mcu.cpu.read_data(TWCR) & TWINT,
        0,
        "START still running at 162"
    );
    r.mcu.step().unwrap();
    assert_eq!(r.mcu.cpu.cycles, 163);
    assert_eq!(
        r.mcu.cpu.read_data(TWCR) & TWINT,
        TWINT,
        "START done at 163"
    );
    assert_eq!(r.mcu.cpu.read_data(TWSR) & 0xF8, 0x08);

    // SLA+W issued at cycle 169 (ldi, sts TWDR, ldi, sts TWCR): done 1440 cycles later.
    r.mcu.run_cycles(1609 - 1 - r.mcu.cpu.cycles).unwrap();
    assert_eq!(r.mcu.cpu.cycles, 1608);
    assert_eq!(
        r.mcu.cpu.read_data(TWCR) & TWINT,
        0,
        "SLA+W still running at 1608"
    );
    r.mcu.step().unwrap();
    assert_eq!(r.mcu.cpu.cycles, 1609);
    assert_eq!(
        r.mcu.cpu.read_data(TWCR) & TWINT,
        TWINT,
        "SLA+W done at 1609"
    );
    assert_eq!(r.mcu.cpu.read_data(TWSR) & 0xF8, 0x18);
    assert_eq!(log.borrow().as_slice(), &[Ev::Start(false)]);
}

#[test]
fn bit_period_follows_prescaler() {
    // Period = 16 + 2*TWBR*4^TWPS cycles; START takes one period.
    let cases = [
        (72u8, 0u8, 160u32),
        (72, 1, 592),
        (10, 2, 16 + 2 * 10 * 16),
        (0, 3, 16),
    ];
    for (twbr, twps, period) in cases {
        let words = [ldi16(TWINT | TWSTA | TWEN), STS_R16, TWCR];
        let mut r = rig_with(&words, vec![]);
        configure_bitrate(&mut r, twbr, twps);
        r.mcu.run_cycles(3).unwrap(); // ldi + sts: START begins
        let t0 = r.mcu.cpu.cycles;
        while r.mcu.cpu.read_data(TWCR) & TWINT == 0 {
            r.mcu.step().unwrap();
            assert!(r.mcu.cpu.cycles - t0 <= 10_000);
        }
        assert_eq!(
            r.mcu.cpu.cycles - t0,
            u64::from(period),
            "twbr={twbr} twps={twps}"
        );
    }
}

#[test]
fn write_transaction_to_mock_device() {
    let mut r = rig();
    configure_bitrate(&mut r, 72, 0);
    assert_eq!(drive(&mut r, None, TWINT | TWSTA | TWEN), 0x08, "START");
    assert_eq!(drive(&mut r, Some(0xA0), TWINT | TWEN), 0x18, "SLA+W ACK");
    assert_eq!(drive(&mut r, Some(0x42), TWINT | TWEN), 0x28, "data ACK");
    stop(&mut r);
    assert_eq!(
        r.log.borrow().as_slice(),
        &[Ev::Start(false), Ev::Write(0x42), Ev::Stop]
    );
}

#[test]
fn read_transaction_from_mock_device() {
    let mut r = rig();
    configure_bitrate(&mut r, 72, 0);
    assert_eq!(drive(&mut r, None, TWINT | TWSTA | TWEN), 0x08, "START");
    assert_eq!(drive(&mut r, Some(0xA1), TWINT | TWEN), 0x40, "SLA+R ACK");
    assert_eq!(
        drive(&mut r, None, TWINT | TWEA | TWEN),
        0x50,
        "data received ACK"
    );
    assert_eq!(r.mcu.cpu.read_data(TWDR), 0x9E, "byte in TWDR");
    assert_eq!(
        drive(&mut r, None, TWINT | TWEN),
        0x58,
        "data received NACK"
    );
    stop(&mut r);
    assert_eq!(
        r.log.borrow().as_slice(),
        &[Ev::Start(true), Ev::Read(false), Ev::Read(true), Ev::Stop]
    );
}

#[test]
fn address_nack_when_no_device_matches() {
    let mut r = rig();
    configure_bitrate(&mut r, 72, 0);
    assert_eq!(drive(&mut r, None, TWINT | TWSTA | TWEN), 0x08);
    assert_eq!(
        drive(&mut r, Some(0xA2), TWINT | TWEN),
        0x20,
        "SLA+W NACK (0x51)"
    );
    stop(&mut r);
    assert!(r.log.borrow().is_empty(), "no device addressed");
}

#[test]
fn read_address_nack_status_0x48() {
    let mut r = rig();
    configure_bitrate(&mut r, 72, 0);
    assert_eq!(drive(&mut r, None, TWINT | TWSTA | TWEN), 0x08);
    assert_eq!(
        drive(&mut r, Some(0xA3), TWINT | TWEN),
        0x48,
        "SLA+R NACK (0x51)"
    );
}

#[test]
fn data_nack_status_0x30() {
    let log: Log = Rc::default();
    let dev = Box::new(Mock {
        addr: 0x50,
        ack: false,
        reply: 0,
        log: log.clone(),
    });
    let mut r = rig_with(&[], vec![dev]);
    r.log = log.clone();
    configure_bitrate(&mut r, 72, 0);
    assert_eq!(drive(&mut r, None, TWINT | TWSTA | TWEN), 0x08);
    assert_eq!(drive(&mut r, Some(0xA0), TWINT | TWEN), 0x18);
    assert_eq!(drive(&mut r, Some(0x11), TWINT | TWEN), 0x30, "data NACK");
    assert_eq!(
        log.borrow().as_slice(),
        &[Ev::Start(false), Ev::Write(0x11)]
    );
}

#[test]
fn repeated_start_status_0x10() {
    let mut r = rig();
    configure_bitrate(&mut r, 72, 0);
    assert_eq!(drive(&mut r, None, TWINT | TWSTA | TWEN), 0x08);
    assert_eq!(drive(&mut r, Some(0xA0), TWINT | TWEN), 0x18);
    assert_eq!(drive(&mut r, Some(0x01), TWINT | TWEN), 0x28);
    assert_eq!(
        drive(&mut r, None, TWINT | TWSTA | TWEN),
        0x10,
        "REPEATED START"
    );
    assert_eq!(drive(&mut r, Some(0xA1), TWINT | TWEN), 0x40);
    stop(&mut r);
}

#[test]
fn interrupt_only_when_twie_set() {
    // Without TWIE: TWINT set, no vector pending.
    let mut r = rig();
    configure_bitrate(&mut r, 72, 0);
    assert_eq!(drive(&mut r, None, TWINT | TWSTA | TWEN), 0x08);
    assert!(!r.mcu.with_irq(|i| i.is_pending(VEC_TWI)));

    // With TWIE: vector raised when TWINT is set.
    let mut r = rig();
    configure_bitrate(&mut r, 72, 0);
    r.mcu.cpu.write_data(TWCR, TWINT | TWSTA | TWEN | TWIE);
    r.mcu.run_cycles(200).unwrap();
    assert!(r.mcu.with_irq(|i| i.is_pending(VEC_TWI)));
    // Clearing TWINT by writing 1 (with TWIE still set) releases the vector.
    r.mcu.cpu.write_data(TWCR, TWINT | TWEN | TWIE);
    assert!(!r.mcu.with_irq(|i| i.is_pending(VEC_TWI)));
}

#[test]
fn arbitrary_register_values_never_panic() {
    let log: Log = Rc::default();
    let mut r = rig_with(&[], vec![eeprom(&log)]);
    for twcr in 0..=255u8 {
        for twsr in [0x00u8, 0x03, 0xFF] {
            r.mcu.cpu.write_data(TWSR, twsr);
            r.mcu.cpu.write_data(TWBR, twcr);
            r.mcu.cpu.write_data(TWDR, twcr ^ 0xA0);
            r.mcu.cpu.write_data(TWCR, twcr);
            r.mcu.run_cycles(3000).unwrap();
            let _ = r.mcu.cpu.read_data(TWSR);
            let _ = r.mcu.cpu.read_data(TWDR);
        }
    }
}
