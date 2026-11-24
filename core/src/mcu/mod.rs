//! MCU = CPU + peripherals. See `docs/peripherals.md` for how to add a peripheral.
pub mod adc;
pub mod assemble;
pub mod bus;
pub mod gpio;
pub mod irq;
pub mod regmap_atmega2560;
pub mod regmap_atmega328p;
pub mod spi;
pub mod timer16;
pub mod timer8;
pub mod twi;
pub mod usart;

pub use bus::{Ctx, Peripheral, Pin, PinBus, PinEvent};
pub use irq::IrqController;

use crate::cpu::{Cpu, CpuError};
use bus::{McuBus, Shared};
use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum McuError {
    /// Two peripherals (or one peripheral twice) claim the same data address.
    AddressConflict {
        addr: u16,
        first: usize,
        second: usize,
    },
    /// A peripheral claims an address outside `0x20..=ext_io_end`.
    AddressOutOfRange { addr: u16, peripheral: usize },
}

impl fmt::Display for McuError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            McuError::AddressConflict {
                addr,
                first,
                second,
            } => write!(
                f,
                "address {addr:#05X} claimed by peripherals {first} and {second}"
            ),
            McuError::AddressOutOfRange { addr, peripheral } => write!(
                f,
                "peripheral {peripheral} claims address {addr:#05X} outside the I/O area"
            ),
        }
    }
}
impl std::error::Error for McuError {}

/// Number of external pins tracked by the `PinBus` (Arduino digital index 0..=69).
pub const PIN_COUNT: usize = 70;

pub struct Mcu {
    pub cpu: Cpu,
    shared: Rc<RefCell<Shared>>,
}

impl Mcu {
    /// Attach `peripherals` to `cpu`. Fails if two peripherals own the same address.
    pub fn new(mut cpu: Cpu, peripherals: Vec<Box<dyn Peripheral>>) -> Result<Mcu, McuError> {
        let end = cpu.config.ext_io_end;
        let mut owner: Vec<Option<u16>> = vec![None; end as usize + 1];
        for (i, p) in peripherals.iter().enumerate() {
            for range in p.addresses() {
                for addr in range.clone() {
                    if addr < 0x20 || addr > end {
                        return Err(McuError::AddressOutOfRange {
                            addr,
                            peripheral: i,
                        });
                    }
                    if let Some(first) = owner[addr as usize] {
                        return Err(McuError::AddressConflict {
                            addr,
                            first: first as usize,
                            second: i,
                        });
                    }
                    owner[addr as usize] = Some(i as u16);
                }
            }
        }
        let shared = Rc::new(RefCell::new(Shared {
            peripherals,
            owner,
            irq: IrqController::new(),
            pins: PinBus::new(PIN_COUNT),
            pending: 0,
            deadline: 0,
            accessed: false,
        }));
        cpu.set_io_bus(Box::new(McuBus(shared.clone())));
        Ok(Mcu { cpu, shared })
    }

    /// Execute one instruction (or interrupt entry), then tick every peripheral by the cycles
    /// it consumed. Returns those cycles. Peripheral registers read during the instruction
    /// reflect the state at the instruction's start.
    pub fn step(&mut self) -> Result<u32, CpuError> {
        let cycles = self.cpu.step()?;
        let mut s = self.shared.borrow_mut();
        let s = &mut *s;
        s.pins.advance(u64::from(cycles));
        let mut ctx = Ctx {
            irq: &mut s.irq,
            pins: &mut s.pins,
        };
        for p in &mut s.peripherals {
            p.tick(cycles, &mut ctx);
        }
        Ok(cycles)
    }

    /// Step until at least `cycles` more cycles have elapsed.
    ///
    /// Exactly equivalent to calling [`Mcu::step`] in a loop, but faster: peripheral ticks are
    /// deferred and handed over in one lump while no peripheral can produce an effect (see
    /// `Peripheral::cycles_until_event`). Pending cycles are flushed before any peripheral
    /// register access, before an interrupt is acknowledged, when an event is due, and on
    /// return, so peripherals observe the same state, at the same instruction boundaries, as
    /// with per-instruction ticking.
    pub fn run_cycles(&mut self, cycles: u64) -> Result<(), CpuError> {
        let target = self.cpu.cycles + cycles;
        {
            let mut s = self.shared.borrow_mut();
            s.flush();
            s.refresh_deadline();
        }
        while self.cpu.cycles < target {
            let c = match self.cpu.step() {
                Ok(c) => c,
                Err(e) => {
                    self.shared.borrow_mut().flush();
                    return Err(e);
                }
            };
            let mut s = self.shared.borrow_mut();
            s.pending += u64::from(c);
            if s.accessed || s.pending >= s.deadline {
                s.accessed = false;
                s.flush();
                s.refresh_deadline();
            }
        }
        self.shared.borrow_mut().flush();
        Ok(())
    }

    /// Reset CPU (flash kept), peripherals, pending interrupts and MCU-side pin state.
    pub fn reset(&mut self) {
        self.cpu.reset();
        let mut s = self.shared.borrow_mut();
        s.pending = 0;
        s.deadline = 0;
        s.accessed = false;
        for p in &mut s.peripherals {
            p.reset();
        }
        s.irq.reset();
        s.pins.reset();
    }

    /// Run `f` with the external pin state (breadboard / GUI side).
    pub fn with_pins<R>(&self, f: impl FnOnce(&mut PinBus) -> R) -> R {
        f(&mut self.shared.borrow_mut().pins)
    }
    /// Run `f` with the interrupt controller.
    pub fn with_irq<R>(&self, f: impl FnOnce(&mut IrqController) -> R) -> R {
        f(&mut self.shared.borrow_mut().irq)
    }
}
