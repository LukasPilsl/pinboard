//! TWI (two-wire serial, I2C) master peripheral (`TWBR`, `TWSR`, `TWAR`, `TWDR`, `TWCR`,
//! `TWAMR`), behaviour level with exact bit timing. Slave mode is not modelled.
//!
//! Sequencing follows the datasheet: software writes TWCR with TWINT set (and TWEN) to start
//! the operation that TWSTA, TWSTO, TWEA and the current TWSR status select. The operation
//! runs for its bus time and then sets TWINT and TWSR. TWINT is cleared by writing a 1 to it.
//! A STOP does not set TWINT (datasheet).
//!
//! Timing: one SCL period is `16 + 2 * TWBR * 4^TWPS` CPU cycles. A byte (8 data bits and
//! ACK/NACK) takes 9 periods; START and STOP take 1 period each (STA+STO together take 2). The
//! operation starts after the instruction that writes TWCR, so that instruction's cycles are
//! not counted.
//!
//! Devices are host-side [`I2cDevice`]s attached through a [`TwiBus`]. A SLA byte with no
//! matching device is NACKed (0x20 / 0x48). The interrupt line is raised only while TWINT and
//! TWIE are both set.
//! Note: SDA/SCL are not driven on the PinBus; devices attach through the handle.

use super::bus::{Ctx, Peripheral, PinBus};
use super::irq::IrqController;
use super::regmap_atmega328p::{TWAMR, TWAR, TWBR, TWCR, TWDR, TWSR};
use std::cell::RefCell;
use std::ops::RangeInclusive;
use std::rc::Rc;

// TWCR bits.
const TWINT: u8 = 0x80;
const TWEA: u8 = 0x40;
const TWSTA: u8 = 0x20;
const TWSTO: u8 = 0x10;
const TWEN: u8 = 0x04;
const TWIE: u8 = 0x01;

/// TWSR status codes (bits 7:3; bits 1:0 are the prescaler).
const STATUS_IDLE: u8 = 0xF8;
const STATUS_START: u8 = 0x08;
const STATUS_REPEATED_START: u8 = 0x10;
const STATUS_SLAW_ACK: u8 = 0x18;
const STATUS_SLAW_NACK: u8 = 0x20;
const STATUS_DATA_ACK: u8 = 0x28;
const STATUS_DATA_NACK: u8 = 0x30;
const STATUS_SLAR_ACK: u8 = 0x40;
const STATUS_SLAR_NACK: u8 = 0x48;
const STATUS_DATA_RECEIVED_ACK: u8 = 0x50;
const STATUS_DATA_RECEIVED_NACK: u8 = 0x58;

/// Bits per byte on the bus: 8 data bits and the ACK/NACK bit.
const BUS_BITS_PER_BYTE: u32 = 9;

/// Host-side device on the I2C bus.
pub trait I2cDevice {
    /// 7-bit slave address.
    fn address(&self) -> u8;
    /// Master writes `byte`. Returns `true` for ACK.
    fn write(&mut self, byte: u8) -> bool;
    /// Master reads one byte. `last` is true when the master answers with NACK.
    fn read(&mut self, last: bool) -> u8;
    /// Addressed with SLA+R (`read` true) or SLA+W (`read` false).
    fn start(&mut self, read: bool);
    /// Bus released by a STOP condition (or by disabling TWI) while addressed.
    fn stop(&mut self);
}

/// Shared handle between the TWI peripheral and host-side devices. Clones share the device list.
#[derive(Clone, Default)]
pub struct TwiBus(Rc<RefCell<Vec<Box<dyn I2cDevice>>>>);

impl TwiBus {
    pub fn new() -> Self {
        Self::default()
    }

    /// Attach a device. Devices are matched by address in attach order.
    pub fn attach(&self, device: Box<dyn I2cDevice>) {
        if let Ok(mut devices) = self.0.try_borrow_mut() {
            devices.push(device);
        }
    }
}

/// Bus operation selected by a TWCR write, run to completion by `tick`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Op {
    /// START (repeated if the bus is already held). `stop_first`: STA and STO together.
    Start {
        stop_first: bool,
    },
    Stop,
    /// Send SLA+R/W from TWDR.
    Connect,
    /// Send the byte in TWDR.
    Write,
    /// Receive a byte; `ack` is TWEA at the time of the write.
    Read {
        ack: bool,
    },
}

pub struct Twi {
    /// State touched since the last full tick (idle fast path).
    dirty: bool,
    /// Interrupt-controller version after the last full tick.
    last_irq: u64,
    ranges: [RangeInclusive<u16>; 1],
    vector: u8,
    bus: TwiBus,
    twbr: u8,
    /// Prescaler, TWPS (0..=3).
    twps: u8,
    twar: u8,
    twamr: u8,
    twdr: u8,
    status: u8,
    twint: bool,
    twea: bool,
    twsta: bool,
    twsto: bool,
    twen: bool,
    twie: bool,
    op: Option<Op>,
    remaining: u32,
    start_pending: bool,
    /// Index into the bus device list of the addressed device.
    selected: Option<usize>,
}

impl Twi {
    /// `vector` is the TWI vector of the chip (`VEC_TWI`: 24 on the 328P, 39 on the 2560).
    // One address range by design: `addresses()` returns a list of ranges.
    #[allow(clippy::single_range_in_vec_init)]
    pub fn new(bus: TwiBus, vector: u8) -> Self {
        Twi {
            ranges: [TWBR..=TWAMR],
            vector,
            bus,
            twbr: 0,
            twps: 0,
            twar: 0,
            twamr: 0,
            twdr: 0,
            status: STATUS_IDLE,
            twint: false,
            twea: false,
            twsta: false,
            twsto: false,
            twen: false,
            twie: false,
            op: None,
            remaining: 0,
            dirty: true,
            last_irq: 0,
            start_pending: false,
            selected: None,
        }
    }

    /// One SCL period in CPU cycles.
    fn bit_cycles(&self) -> u32 {
        16 + 2 * u32::from(self.twbr) * (1u32 << (2 * u32::from(self.twps & 3)))
    }

    fn op_cycles(&self, op: Op) -> u32 {
        let bit = self.bit_cycles();
        match op {
            Op::Start { stop_first: true } => 2 * bit,
            Op::Start { stop_first: false } | Op::Stop => bit,
            Op::Connect | Op::Write | Op::Read { .. } => BUS_BITS_PER_BYTE * bit,
        }
    }

    fn twcr(&self) -> u8 {
        (if self.twint { TWINT } else { 0 })
            | (if self.twea { TWEA } else { 0 })
            | (if self.twsta { TWSTA } else { 0 })
            | (if self.twsto { TWSTO } else { 0 })
            | (if self.twen { TWEN } else { 0 })
            | (if self.twie { TWIE } else { 0 })
    }

    /// Choose the operation for a TWCR write that set TWINT. Does nothing for statuses in
    /// which the datasheet gives no action for the requested command.
    fn begin(&mut self) {
        let op = if self.twsta {
            Op::Start {
                stop_first: self.twsto,
            }
        } else if self.twsto {
            Op::Stop
        } else {
            match self.status {
                STATUS_START | STATUS_REPEATED_START => Op::Connect,
                STATUS_SLAW_ACK | STATUS_DATA_ACK => Op::Write,
                STATUS_SLAR_ACK | STATUS_DATA_RECEIVED_ACK => Op::Read { ack: self.twea },
                _ => return,
            }
        };
        self.remaining = self.op_cycles(op);
        self.op = Some(op);
        self.start_pending = true;
    }

    /// Run `f` on the device list, or return `None` if the list is busy.
    fn with_devices<R>(
        bus: &TwiBus,
        f: impl FnOnce(&mut Vec<Box<dyn I2cDevice>>) -> R,
    ) -> Option<R> {
        bus.0.try_borrow_mut().ok().map(|mut d| f(&mut d))
    }

    /// Send STOP to the addressed device and deselect it.
    fn release(&mut self) {
        if let Some(i) = self.selected.take() {
            let bus = self.bus.clone();
            Self::with_devices(&bus, |d| {
                if let Some(dev) = d.get_mut(i) {
                    dev.stop();
                }
            });
        }
    }

    fn complete(&mut self, op: Op) {
        let bus = self.bus.clone();
        match op {
            Op::Start { stop_first } => {
                if stop_first {
                    self.release();
                    self.twsto = false;
                }
                let idle = stop_first || self.status == STATUS_IDLE;
                self.status = if idle {
                    STATUS_START
                } else {
                    STATUS_REPEATED_START
                };
                self.twsta = false;
                self.twint = true;
            }
            Op::Stop => {
                self.release();
                self.twsto = false;
                self.status = STATUS_IDLE;
                // TWINT is not set after a STOP condition.
            }
            Op::Connect => {
                let sla = self.twdr;
                let read = sla & 1 != 0;
                let addr = sla >> 1;
                self.selected = Self::with_devices(&bus, |d| {
                    let i = d.iter().position(|dev| dev.address() == addr)?;
                    d[i].start(read);
                    Some(i)
                })
                .flatten();
                let ack = self.selected.is_some();
                self.status = match (read, ack) {
                    (false, true) => STATUS_SLAW_ACK,
                    (false, false) => STATUS_SLAW_NACK,
                    (true, true) => STATUS_SLAR_ACK,
                    (true, false) => STATUS_SLAR_NACK,
                };
                self.twint = true;
            }
            Op::Write => {
                let byte = self.twdr;
                let sel = self.selected;
                let ack = Self::with_devices(&bus, |d| {
                    sel.and_then(|i| d.get_mut(i))
                        .is_some_and(|dev| dev.write(byte))
                })
                .unwrap_or(false);
                self.status = if ack {
                    STATUS_DATA_ACK
                } else {
                    STATUS_DATA_NACK
                };
                self.twint = true;
            }
            Op::Read { ack } => {
                let sel = self.selected;
                let byte = Self::with_devices(&bus, |d| {
                    sel.and_then(|i| d.get_mut(i))
                        .map_or(0xFF, |dev| dev.read(!ack))
                })
                .unwrap_or(0xFF);
                self.twdr = byte;
                self.status = if ack {
                    STATUS_DATA_RECEIVED_ACK
                } else {
                    STATUS_DATA_RECEIVED_NACK
                };
                self.twint = true;
            }
        }
    }

    /// Raise the TWI vector only while TWINT and TWIE are both set; clear it otherwise.
    fn sync_irq(&self, ctx: &mut Ctx) {
        if self.twint && self.twie {
            ctx.irq.raise(self.vector);
        } else {
            ctx.irq.clear(self.vector);
        }
    }

    fn write_twcr(&mut self, value: u8, ctx: &mut Ctx) {
        self.twea = value & TWEA != 0;
        self.twsta = value & TWSTA != 0;
        self.twsto = value & TWSTO != 0;
        self.twen = value & TWEN != 0;
        self.twie = value & TWIE != 0;
        if !self.twen {
            self.disable();
        } else if value & TWINT != 0 {
            self.twint = false;
            if self.op.is_none() {
                self.begin();
            }
        }
        self.sync_irq(ctx);
    }

    /// TWEN cleared: abandon any operation, release the device and return to idle.
    fn disable(&mut self) {
        self.release();
        self.op = None;
        self.remaining = 0;
        self.start_pending = false;
        self.status = STATUS_IDLE;
        self.twint = false;
        self.twsta = false;
        self.twsto = false;
    }
}

impl Peripheral for Twi {
    fn addresses(&self) -> &[RangeInclusive<u16>] {
        &self.ranges
    }

    fn read(&mut self, addr: u16, stored: u8, _ctx: &mut Ctx) -> u8 {
        self.dirty = true;
        match addr {
            TWBR => self.twbr,
            TWSR => self.status | self.twps,
            TWAR => self.twar,
            TWDR => self.twdr,
            TWCR => self.twcr(),
            TWAMR => self.twamr,
            _ => stored,
        }
    }

    fn write(&mut self, addr: u16, value: u8, _stored: u8, ctx: &mut Ctx) -> u8 {
        self.dirty = true;
        match addr {
            TWBR => self.twbr = value,
            TWSR => self.twps = value & 0x03,
            TWAR => self.twar = value,
            TWDR => self.twdr = value,
            TWCR => self.write_twcr(value, ctx),
            TWAMR => self.twamr = value,
            _ => {}
        }
        value
    }

    fn cycles_until_event(&self, irq: &IrqController, _pins: &PinBus) -> u64 {
        // Same idle condition as the fast path in `tick`.
        if !self.dirty && !self.start_pending && self.op.is_none() && irq.version() == self.last_irq
        {
            u64::MAX
        } else {
            0
        }
    }

    fn tick(&mut self, cycles: u32, ctx: &mut Ctx) {
        if !self.dirty
            && !self.start_pending
            && self.op.is_none()
            && ctx.irq.version() == self.last_irq
        {
            return;
        }
        if self.start_pending {
            self.start_pending = false;
        } else if let Some(op) = self.op {
            if cycles >= self.remaining {
                self.remaining = 0;
                self.op = None;
                self.complete(op);
            } else {
                self.remaining -= cycles;
            }
        }
        self.sync_irq(ctx);
        self.dirty = false;
        self.last_irq = ctx.irq.version();
    }

    fn reset(&mut self) {
        self.dirty = true;
        self.release();
        self.twbr = 0;
        self.twps = 0;
        self.twar = 0;
        self.twamr = 0;
        self.twdr = 0;
        self.status = STATUS_IDLE;
        self.twint = false;
        self.twea = false;
        self.twsta = false;
        self.twsto = false;
        self.twen = false;
        self.twie = false;
        self.op = None;
        self.remaining = 0;
        self.start_pending = false;
    }
}
