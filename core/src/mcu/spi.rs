//! SPI peripheral (`SPCR`, `SPSR`, `SPDR`): master and slave, behaviour level with exact
//! byte timing.
//!
//! Master: a write to SPDR with SPE and MSTR set (and no transfer running) starts an 8-bit
//! transfer that takes `8 * divider` CPU cycles (SCK = F_CPU / divider, eight SCK periods per
//! byte; divider from SPR1:0 and SPI2X). The byte is exchanged with the attached [`SpiDevice`]
//! when the transfer completes, and then SPIF is set. An SPDR write is treated as happening at
//! the end of the instruction that performs it, so that instruction's cycles are not counted.
//!
//! Slave: the host pushes bytes through [`SpiBus::push_slave`]. Each received byte replaces the
//! SPDR read value and sets SPIF on the next tick.
//!
//! SPIF and WCOL are cleared by reading SPSR while set and then accessing SPDR, and SPIF is
//! also cleared when the SPI vector is taken. The interrupt line is raised only while SPIF and
//! SPIE are both set. The vector number differs per chip (`VEC_SPI_STC` is 17 on the 328P and
//! 24 on the 2560), so pass the right one to [`Spi::new`]. Register addresses are the same on
//! both chips.
//! Note: the SPI pins (MOSI/MISO/SCK/SS) are not driven and SS master-mode behavior is not modelled; devices attach through the handle.

use super::bus::{Ctx, Peripheral, PinBus};
use super::irq::IrqController;
use super::regmap_atmega328p::{SPCR, SPDR, SPSR};
use std::cell::RefCell;
use std::ops::RangeInclusive;
use std::rc::Rc;

const SPIE: u8 = 0x80;
const SPE: u8 = 0x40;
const MSTR: u8 = 0x10;
const CPOL: u8 = 0x08;
const CPHA: u8 = 0x04;
const SPR_MASK: u8 = 0x03;

const SPIF: u8 = 0x80;
const WCOL: u8 = 0x40;
const SPI2X: u8 = 0x01;

/// Bits per SPI transfer.
const BITS_PER_BYTE: u32 = 8;

/// Host-side device on the master's SPI bus.
pub trait SpiDevice {
    /// Full-duplex exchange of one byte: `mosi` goes in, MISO comes out.
    fn transfer(&mut self, mosi: u8) -> u8;
    /// Clock mode (CPOL, CPHA) of the transfer that follows. Default: ignore.
    fn set_mode(&mut self, _cpol: bool, _cpha: bool) {}
}

#[derive(Default)]
struct SpiShared {
    device: Option<Box<dyn SpiDevice>>,
    /// Mirror of `SPE && !MSTR`, so the host can tell whether the MCU answers.
    slave_enabled: bool,
    /// Mirror of SPDR as written by the CPU: the byte a slave shifts out.
    slave_out: u8,
    /// Bytes pushed by the host, waiting for the next tick.
    slave_in: Vec<u8>,
}

/// Shared handle between the SPI peripheral and host-side devices. Clones share state:
/// pass one clone to [`Spi::new`] and keep another to attach devices.
#[derive(Clone, Default)]
pub struct SpiBus(Rc<RefCell<SpiShared>>);

impl SpiBus {
    pub fn new() -> Self {
        Self::default()
    }

    /// Attach the device answering master transfers, replacing any previous one.
    pub fn attach(&self, device: Box<dyn SpiDevice>) {
        if let Ok(mut s) = self.0.try_borrow_mut() {
            s.device = Some(device);
        }
    }

    /// Remove and return the attached device.
    pub fn detach(&self) -> Option<Box<dyn SpiDevice>> {
        self.0
            .try_borrow_mut()
            .ok()
            .and_then(|mut s| s.device.take())
    }

    /// Slave mode: the host clocks `byte` into the MCU. Returns the byte the MCU shifts out
    /// (its SPDR as last written), or 0xFF when the MCU is not in slave mode. SPIF is set on
    /// the MCU's next tick.
    pub fn push_slave(&self, byte: u8) -> u8 {
        let Ok(mut s) = self.0.try_borrow_mut() else {
            return 0xFF;
        };
        if !s.slave_enabled {
            return 0xFF;
        }
        s.slave_in.push(byte);
        s.slave_out
    }
}

/// SPI peripheral attached to the data-space registers `SPCR`..`SPDR` (0x4C..=0x4E).
pub struct Spi {
    /// State touched since the last full tick (idle fast path).
    dirty: bool,
    /// Interrupt-controller version after the last full tick.
    last_irq: u64,
    ranges: [RangeInclusive<u16>; 1],
    vector: u8,
    bus: SpiBus,
    spcr: u8,
    spi2x: bool,
    spif: bool,
    wcol: bool,
    /// Set by an SPSR read that saw SPIF or WCOL; the next SPDR access clears both.
    spsr_seen: bool,
    /// Byte to shift out (latched at transfer start / last SPDR write).
    tx: u8,
    /// Byte last received (SPDR read value).
    rx: u8,
    /// Cycles left in the running master transfer; 0 = idle.
    remaining: u32,
    /// The instruction that started the transfer is the one being ticked: do not count it.
    start_pending: bool,
}

impl Spi {
    /// `vector` is the SPI transfer-complete vector of the chip (see module docs).
    // One address range by design: `addresses()` returns a list of ranges.
    #[allow(clippy::single_range_in_vec_init)]
    pub fn new(bus: SpiBus, vector: u8) -> Self {
        Spi {
            ranges: [SPCR..=SPDR],
            vector,
            bus,
            spcr: 0,
            spi2x: false,
            spif: false,
            wcol: false,
            spsr_seen: false,
            tx: 0,
            rx: 0,
            remaining: 0,
            dirty: true,
            last_irq: 0,
            start_pending: false,
        }
    }

    fn enabled(&self) -> bool {
        self.spcr & SPE != 0
    }
    fn master(&self) -> bool {
        self.spcr & (SPE | MSTR) == (SPE | MSTR)
    }
    fn slave(&self) -> bool {
        self.spcr & (SPE | MSTR) == SPE
    }
    fn spie(&self) -> bool {
        self.spcr & SPIE != 0
    }

    fn spsr(&self) -> u8 {
        (if self.spif { SPIF } else { 0 })
            | (if self.wcol { WCOL } else { 0 })
            | (if self.spi2x { SPI2X } else { 0 })
    }

    /// SCK divider from SPR1:0 and SPI2X (datasheet Table 19-5).
    fn divider(&self) -> u32 {
        match (self.spi2x, self.spcr & SPR_MASK) {
            (false, 0) => 4,
            (false, 1) => 16,
            (false, 2) => 64,
            (false, _) => 128,
            (true, 0) => 2,
            (true, 1) => 8,
            (true, 2) => 32,
            (true, _) => 64,
        }
    }

    /// Mirror slave-mode state to the shared bus handle.
    fn publish(&self) {
        if let Ok(mut s) = self.bus.0.try_borrow_mut() {
            s.slave_enabled = self.slave();
            s.slave_out = self.tx;
        }
    }

    fn start_master_transfer(&mut self) {
        self.remaining = BITS_PER_BYTE * self.divider();
        self.start_pending = true;
    }

    /// Exchange the latched byte with the attached device and set SPIF.
    fn complete_master_transfer(&mut self) {
        let cpol = self.spcr & CPOL != 0;
        let cpha = self.spcr & CPHA != 0;
        let mosi = self.tx;
        let miso = match self.bus.0.try_borrow_mut() {
            Ok(mut s) => match s.device.as_mut() {
                Some(d) => {
                    d.set_mode(cpol, cpha);
                    d.transfer(mosi)
                }
                None => 0xFF,
            },
            Err(_) => 0xFF,
        };
        self.rx = miso;
        self.spif = true;
    }

    /// Slave mode: take bytes pushed by the host; the last one becomes SPDR and sets SPIF.
    fn take_slave_bytes(&mut self) {
        let inbox = match self.bus.0.try_borrow_mut() {
            Ok(mut s) => std::mem::take(&mut s.slave_in),
            Err(_) => return,
        };
        if !self.slave() {
            return;
        }
        if let Some(&last) = inbox.last() {
            self.rx = last;
            self.spif = true;
        }
    }

    /// SPSR was read with a flag set, and SPDR is now accessed: clear SPIF and WCOL.
    fn clear_after_access(&mut self) {
        if self.spsr_seen {
            self.spif = false;
            self.wcol = false;
            self.spsr_seen = false;
        }
    }

    /// Raise the SPI vector only while SPIF and SPIE are both set; clear it otherwise.
    fn sync_irq(&self, ctx: &mut Ctx) {
        if self.spif && self.spie() {
            ctx.irq.raise(self.vector);
        } else {
            ctx.irq.clear(self.vector);
        }
    }
}

impl Peripheral for Spi {
    fn addresses(&self) -> &[RangeInclusive<u16>] {
        &self.ranges
    }

    fn read(&mut self, addr: u16, stored: u8, ctx: &mut Ctx) -> u8 {
        self.dirty = true;
        match addr {
            SPCR => self.spcr,
            SPSR => {
                self.spsr_seen = self.spif || self.wcol;
                self.spsr()
            }
            SPDR => {
                self.clear_after_access();
                self.sync_irq(ctx);
                self.rx
            }
            _ => stored,
        }
    }

    fn write(&mut self, addr: u16, value: u8, _stored: u8, ctx: &mut Ctx) -> u8 {
        self.dirty = true;
        match addr {
            SPCR => {
                self.spcr = value;
                if !self.enabled() {
                    self.remaining = 0;
                    self.start_pending = false;
                }
                self.publish();
                self.sync_irq(ctx);
                value
            }
            SPSR => {
                self.spi2x = value & SPI2X != 0;
                value & SPI2X
            }
            SPDR => {
                self.clear_after_access();
                if self.remaining > 0 {
                    // Transfer running: the write is lost and WCOL is set.
                    self.wcol = true;
                } else {
                    self.tx = value;
                    self.publish();
                    if self.master() {
                        self.start_master_transfer();
                    }
                }
                self.sync_irq(ctx);
                value
            }
            _ => value,
        }
    }

    fn cycles_until_event(&self, irq: &IrqController, _pins: &PinBus) -> u64 {
        // Same idle condition as the fast path in `tick`.
        if !self.dirty
            && !self.start_pending
            && self.remaining == 0
            && irq.version() == self.last_irq
            && self.bus.0.try_borrow().is_ok_and(|s| s.slave_in.is_empty())
        {
            u64::MAX
        } else {
            0
        }
    }

    fn tick(&mut self, cycles: u32, ctx: &mut Ctx) {
        if !self.dirty
            && !self.start_pending
            && self.remaining == 0
            && ctx.irq.version() == self.last_irq
            && self.bus.0.try_borrow().is_ok_and(|s| s.slave_in.is_empty())
        {
            return;
        }
        if self.start_pending {
            self.start_pending = false;
        } else if self.remaining > 0 {
            if cycles >= self.remaining {
                self.remaining = 0;
                self.complete_master_transfer();
            } else {
                self.remaining -= cycles;
            }
        }
        self.take_slave_bytes();
        self.sync_irq(ctx);
        self.dirty = false;
        self.last_irq = ctx.irq.version();
    }

    fn on_irq_ack(&mut self, vector: u8, ctx: &mut Ctx) {
        self.dirty = true;
        if vector == self.vector {
            self.spif = false;
            self.sync_irq(ctx);
        }
    }

    fn reset(&mut self) {
        self.dirty = true;
        self.spcr = 0;
        self.spi2x = false;
        self.spif = false;
        self.wcol = false;
        self.spsr_seen = false;
        self.tx = 0;
        self.rx = 0;
        self.remaining = 0;
        self.start_pending = false;
        self.publish();
    }
}
