//! GPIO ports (PINx/DDRx/PORTx), external interrupts (INTn) and pin-change interrupts (PCINTn).
//!
//! Port bits map to Arduino pins through the `Board` (`port`, `bit`, `ext_interrupt` fields).
//! Limitations:
//! - PUD (MCUCR bit 4) is not modelled: an input with DDR=0 and PORT=1 always gets its pull-up.
//! - The PINx synchronizer delay is not modelled: PINx reads show the level immediately.
//! - Edges are sampled once per `tick`, i.e. once per instruction or interrupt entry. A change
//!   that starts and ends within one step is not seen.
//! - The first tick after construction or `reset` only records the pin levels (no edges), so
//!   drive pins and then step at least once before expecting an edge.
//! - A port bit with no Arduino pin reads its PORT bit and has no external level. It can still
//!   produce pin-change edges through PORTx writes.

use super::bus::{Ctx, Peripheral, PinBus};
use super::irq::IrqController;
use super::PIN_COUNT;
use super::{regmap_atmega2560 as m2560, regmap_atmega328p as m328};
use crate::board::Board;
use std::fmt;
use std::ops::RangeInclusive;

/// Largest port count of any supported chip (ATmega2560 has 11).
const MAX_PORTS: usize = 12;

/// Per-chip register and vector layout.
struct Chip {
    /// `(port letter, PINx address)`. DDRx = PINx + 1, PORTx = PINx + 2 on both chips.
    ports: &'static [(u8, u16)],
    eicra: u16,
    eicrb: Option<u16>,
    eimsk: u16,
    eifr: u16,
    pcicr: u16,
    pcifr: u16,
    pcmsk: [u16; 3],
    /// PCMSKn bits that exist (328P PCMSK1 has no bit 7).
    pcmsk_valid: [u8; 3],
    /// `(port letter, bit)` behind each PCINT index: group `g` bit `b` is `pcint_pins[g][b]`.
    /// A group may have fewer entries than 8 (missing bits are not pin-change capable).
    pcint_pins: [&'static [(u8, u8)]; 3],
    pcint_vec: [u8; 3],
    /// Vector of INTn is `int_vec[n]`; the length is the number of INTn lines.
    int_vec: &'static [u8],
}

static UNO_CHIP: Chip = Chip {
    ports: &[(b'B', m328::PINB), (b'C', m328::PINC), (b'D', m328::PIND)],
    eicra: m328::EICRA,
    eicrb: None,
    eimsk: m328::EIMSK,
    eifr: m328::EIFR,
    pcicr: m328::PCICR,
    pcifr: m328::PCIFR,
    pcmsk: [m328::PCMSK0, m328::PCMSK1, m328::PCMSK2],
    pcmsk_valid: [0xFF, 0x7F, 0xFF],
    pcint_pins: [
        &[
            (b'B', 0),
            (b'B', 1),
            (b'B', 2),
            (b'B', 3),
            (b'B', 4),
            (b'B', 5),
            (b'B', 6),
            (b'B', 7),
        ],
        &[
            (b'C', 0),
            (b'C', 1),
            (b'C', 2),
            (b'C', 3),
            (b'C', 4),
            (b'C', 5),
            (b'C', 6),
        ],
        &[
            (b'D', 0),
            (b'D', 1),
            (b'D', 2),
            (b'D', 3),
            (b'D', 4),
            (b'D', 5),
            (b'D', 6),
            (b'D', 7),
        ],
    ],
    pcint_vec: [m328::VEC_PCINT0, m328::VEC_PCINT1, m328::VEC_PCINT2],
    int_vec: &[m328::VEC_INT0, m328::VEC_INT1],
};

static MEGA_CHIP: Chip = Chip {
    ports: &[
        (b'A', m2560::PINA),
        (b'B', m2560::PINB),
        (b'C', m2560::PINC),
        (b'D', m2560::PIND),
        (b'E', m2560::PINE),
        (b'F', m2560::PINF),
        (b'G', m2560::PING),
        (b'H', m2560::PINH),
        (b'J', m2560::PINJ),
        (b'K', m2560::PINK),
        (b'L', m2560::PINL),
    ],
    eicra: m2560::EICRA,
    eicrb: Some(m2560::EICRB),
    eimsk: m2560::EIMSK,
    eifr: m2560::EIFR,
    pcicr: m2560::PCICR,
    pcifr: m2560::PCIFR,
    pcmsk: [m2560::PCMSK0, m2560::PCMSK1, m2560::PCMSK2],
    pcmsk_valid: [0xFF, 0xFF, 0xFF],
    // PCINT8 is PE0 (D0); PCINT9..15 are PJ0..PJ6. Group 1 bit 0 is PCINT8.
    pcint_pins: [
        &[
            (b'B', 0),
            (b'B', 1),
            (b'B', 2),
            (b'B', 3),
            (b'B', 4),
            (b'B', 5),
            (b'B', 6),
            (b'B', 7),
        ],
        &[
            (b'E', 0),
            (b'J', 0),
            (b'J', 1),
            (b'J', 2),
            (b'J', 3),
            (b'J', 4),
            (b'J', 5),
            (b'J', 6),
        ],
        &[
            (b'K', 0),
            (b'K', 1),
            (b'K', 2),
            (b'K', 3),
            (b'K', 4),
            (b'K', 5),
            (b'K', 6),
            (b'K', 7),
        ],
    ],
    pcint_vec: [m2560::VEC_PCINT0, m2560::VEC_PCINT1, m2560::VEC_PCINT2],
    int_vec: &[
        m2560::VEC_INT0,
        m2560::VEC_INT1,
        m2560::VEC_INT2,
        m2560::VEC_INT3,
        m2560::VEC_INT4,
        m2560::VEC_INT5,
        m2560::VEC_INT6,
        m2560::VEC_INT7,
    ],
};

fn chip_for(mcu: &str) -> Option<&'static Chip> {
    match mcu {
        "ATmega328P" => Some(&UNO_CHIP),
        "ATmega2560" => Some(&MEGA_CHIP),
        _ => None,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GpioError {
    /// The board's `mcu` field names a chip this peripheral does not know.
    UnknownMcu(String),
}

impl fmt::Display for GpioError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            GpioError::UnknownMcu(m) => write!(f, "GPIO: no register layout for MCU {m:?}"),
        }
    }
}
impl std::error::Error for GpioError {}

/// Which register a data address belongs to. Port indices refer to `Chip::ports`.
#[derive(Clone, Copy)]
enum Reg {
    Pin(usize),
    Ddr(usize),
    Port(usize),
    Eicra,
    Eicrb,
    Eimsk,
    Eifr,
    Pcicr,
    Pcifr,
    Pcmsk(usize),
}

pub struct Gpio {
    chip: &'static Chip,
    addrs: Vec<RangeInclusive<u16>>,
    ddr: Vec<u8>,
    port: Vec<u8>,
    /// Arduino digital pin behind each (port index, bit), if the board maps one.
    pin_of: Vec<[Option<u8>; 8]>,
    /// (port index, bit) of the pin wired to INTn, if the board maps one.
    int_at: Vec<Option<(usize, usize)>>,
    eicra: u8,
    eicrb: u8,
    eimsk: u8,
    eifr: u8,
    pcicr: u8,
    pcifr: u8,
    pcmsk: [u8; 3],
    /// Port-bit levels sampled at the previous tick.
    prev: [[bool; 8]; MAX_PORTS],
    /// False until the first tick has recorded `prev`.
    sampled: bool,
    /// Registers changed since the last full tick.
    dirty: bool,
    /// Pin / interrupt-controller versions after the last full tick.
    last_pins: u64,
    last_irq: u64,
}

impl Gpio {
    /// Build the GPIO peripheral for `board`. The register layout is chosen from `board.mcu`
    /// and the pin map from each pin's `port`, `bit` and `ext_interrupt`.
    pub fn new(board: &Board) -> Result<Gpio, GpioError> {
        let chip = chip_for(&board.mcu).ok_or_else(|| GpioError::UnknownMcu(board.mcu.clone()))?;
        let nports = chip.ports.len();
        let mut pin_of = vec![[None; 8]; nports];
        let mut int_at = vec![None; chip.int_vec.len()];
        for pin in &board.pins {
            let [letter] = pin.port.as_bytes() else {
                continue;
            };
            let Some(pi) = chip.ports.iter().position(|&(l, _)| l == *letter) else {
                continue;
            };
            if pin.bit > 7 {
                continue;
            }
            let bit = pin.bit as usize;
            if let Ok(arduino) = u8::try_from(pin.digital) {
                if (arduino as usize) < PIN_COUNT && pin_of[pi][bit].is_none() {
                    pin_of[pi][bit] = Some(arduino);
                }
            }
            if let Some(n) = pin.ext_interrupt {
                if let Some(slot) = int_at.get_mut(n as usize) {
                    if slot.is_none() {
                        *slot = Some((pi, bit));
                    }
                }
            }
        }

        let mut addrs: Vec<RangeInclusive<u16>> =
            chip.ports.iter().map(|&(_, pin)| pin..=pin + 2).collect();
        let mut single = vec![chip.eicra, chip.eimsk, chip.eifr, chip.pcicr, chip.pcifr];
        single.extend(chip.eicrb);
        single.extend(chip.pcmsk);
        addrs.extend(single.into_iter().map(|a| a..=a));

        Ok(Gpio {
            chip,
            addrs,
            ddr: vec![0; nports],
            port: vec![0; nports],
            pin_of,
            int_at,
            eicra: 0,
            eicrb: 0,
            eimsk: 0,
            eifr: 0,
            pcicr: 0,
            pcifr: 0,
            pcmsk: [0; 3],
            prev: [[false; 8]; MAX_PORTS],
            sampled: false,
            dirty: true,
            last_pins: 0,
            last_irq: 0,
        })
    }

    fn decode(&self, addr: u16) -> Option<Reg> {
        let c = self.chip;
        for (i, &(_, base)) in c.ports.iter().enumerate() {
            if (base..=base + 2).contains(&addr) {
                return Some(match addr - base {
                    0 => Reg::Pin(i),
                    1 => Reg::Ddr(i),
                    _ => Reg::Port(i),
                });
            }
        }
        if addr == c.eicra {
            return Some(Reg::Eicra);
        }
        if Some(addr) == c.eicrb {
            return Some(Reg::Eicrb);
        }
        if addr == c.eimsk {
            return Some(Reg::Eimsk);
        }
        if addr == c.eifr {
            return Some(Reg::Eifr);
        }
        if addr == c.pcicr {
            return Some(Reg::Pcicr);
        }
        if addr == c.pcifr {
            return Some(Reg::Pcifr);
        }
        c.pcmsk.iter().position(|&a| a == addr).map(Reg::Pcmsk)
    }

    fn int_mask(&self) -> u8 {
        ((1u16 << self.chip.int_vec.len()) - 1) as u8
    }

    fn port_index(&self, letter: u8) -> Option<usize> {
        self.chip.ports.iter().position(|&(l, _)| l == letter)
    }

    /// Level of port `pi` bit `b` as the MCU reads it (PINx): the pin's level if an Arduino pin
    /// is mapped, else the PORT bit.
    fn level(&self, pi: usize, b: usize, pins: &PinBus) -> bool {
        match self.pin_of[pi][b] {
            Some(d) => pins.read_pin(d),
            None => self.port[pi] & (1 << b) != 0,
        }
    }

    /// Push DDR and PORT of port `pi` to the pins: output = DDR, pull-up = input and PORT set.
    fn sync_port(&self, pi: usize, pins: &mut PinBus) {
        for (b, pin) in self.pin_of[pi].iter().enumerate() {
            if let Some(d) = *pin {
                let output = self.ddr[pi] & (1 << b) != 0;
                let out = self.port[pi] & (1 << b) != 0;
                pins.set_mcu(d, output, out, !output && out);
            }
        }
    }

    /// Interrupt sense control of INTn (0 low level, 1 any change, 2 falling, 3 rising).
    fn int_mode(&self, n: usize) -> u8 {
        let (reg, shift) = if n < 4 {
            (self.eicra, 2 * n)
        } else {
            (self.eicrb, 2 * (n - 4))
        };
        (reg >> shift) & 3
    }
}

impl Peripheral for Gpio {
    fn addresses(&self) -> &[RangeInclusive<u16>] {
        &self.addrs
    }

    fn read(&mut self, addr: u16, stored: u8, ctx: &mut Ctx) -> u8 {
        match self.decode(addr) {
            Some(Reg::Pin(i)) => (0..8).fold(0u8, |acc, b| {
                if self.level(i, b, ctx.pins) {
                    acc | (1 << b)
                } else {
                    acc
                }
            }),
            Some(Reg::Ddr(i)) => self.ddr[i],
            Some(Reg::Port(i)) => self.port[i],
            Some(Reg::Eicra) => self.eicra,
            Some(Reg::Eicrb) => self.eicrb,
            Some(Reg::Eimsk) => self.eimsk,
            Some(Reg::Eifr) => self.eifr,
            Some(Reg::Pcicr) => self.pcicr,
            Some(Reg::Pcifr) => self.pcifr,
            Some(Reg::Pcmsk(g)) => self.pcmsk[g],
            None => stored,
        }
    }

    fn write(&mut self, addr: u16, value: u8, stored: u8, ctx: &mut Ctx) -> u8 {
        let Some(reg) = self.decode(addr) else {
            return stored;
        };
        self.dirty = true;
        match reg {
            // Writing 1 to PINx toggles PORTx, whatever DDRx is.
            Reg::Pin(i) => {
                self.port[i] ^= value;
                self.sync_port(i, ctx.pins);
            }
            Reg::Ddr(i) => {
                self.ddr[i] = value;
                self.sync_port(i, ctx.pins);
            }
            Reg::Port(i) => {
                self.port[i] = value;
                self.sync_port(i, ctx.pins);
            }
            Reg::Eicra => self.eicra = value,
            Reg::Eicrb => self.eicrb = value,
            Reg::Eimsk => self.eimsk = value & self.int_mask(),
            // Flags are cleared by writing 1.
            Reg::Eifr => self.eifr &= !(value & self.int_mask()),
            Reg::Pcicr => self.pcicr = value & 0b111,
            Reg::Pcifr => self.pcifr &= !(value & 0b111),
            Reg::Pcmsk(g) => self.pcmsk[g] = value & self.chip.pcmsk_valid[g],
        }
        value
    }

    /// SBI/CBI: PINx and the write-1-to-clear flags EIFR/PCIFR see only the addressed bit.
    fn write_bit(&mut self, addr: u16, bit: u8, set: bool, stored: u8, ctx: &mut Ctx) -> u8 {
        let m = 1u8 << (bit & 7);
        match self.decode(addr) {
            Some(Reg::Pin(_)) | Some(Reg::Eifr) | Some(Reg::Pcifr) => {
                if set {
                    self.write(addr, m, stored, ctx)
                } else {
                    // Writing 0 has no effect.
                    stored
                }
            }
            _ => {
                let cur = self.read(addr, stored, ctx);
                let v = if set { cur | m } else { cur & !m };
                self.write(addr, v, stored, ctx)
            }
        }
    }

    fn cycles_until_event(&self, irq: &IrqController, pins: &PinBus) -> u64 {
        // Same condition as the idle fast path in `tick`: time itself changes nothing.
        if !self.dirty && pins.version() == self.last_pins && irq.version() == self.last_irq {
            u64::MAX
        } else {
            0
        }
    }

    fn tick(&mut self, _cycles: u32, ctx: &mut Ctx) {
        // Idle fast path: with unchanged registers, pins and interrupt lines the full tick
        // below is a no-op (levels equal `prev`, so no edges; raise/clear are idempotent).
        if !self.dirty && ctx.pins.version() == self.last_pins && ctx.irq.version() == self.last_irq
        {
            return;
        }
        let nports = self.chip.ports.len();
        let mut now = [[false; 8]; MAX_PORTS];
        for (pi, row) in now.iter_mut().enumerate().take(nports) {
            for (b, lvl) in row.iter_mut().enumerate() {
                *lvl = self.level(pi, b, ctx.pins);
            }
        }

        if self.sampled {
            // Pin-change flags: any change on a masked PCINT bit of the group.
            for (g, pins) in self.chip.pcint_pins.iter().enumerate() {
                let changed = pins.iter().enumerate().any(|(b, &(letter, bit))| {
                    let masked = self.pcmsk[g] & (1 << b) != 0;
                    masked
                        && self.port_index(letter).is_some_and(|pi| {
                            let bit = bit as usize;
                            now[pi][bit] != self.prev[pi][bit]
                        })
                });
                if changed {
                    self.pcifr |= 1 << g;
                }
            }
            // INTn flags for edge modes (level mode has no flag).
            for n in 0..self.chip.int_vec.len() {
                let Some((pi, b)) = self.int_at[n] else {
                    continue;
                };
                let (prev, cur) = (self.prev[pi][b], now[pi][b]);
                let edge = match self.int_mode(n) {
                    1 => prev != cur,
                    2 => prev && !cur,
                    3 => !prev && cur,
                    _ => false,
                };
                if edge {
                    self.eifr |= 1 << n;
                }
            }
        }
        self.prev = now;
        self.sampled = true;

        // Interrupt lines: level mode asserts while the pin is low; flagged modes assert while
        // the flag is set. Both need the enable bit.
        for (n, &vector) in self.chip.int_vec.iter().enumerate() {
            let enabled = self.eimsk & (1 << n) != 0;
            let pending = enabled
                && match self.int_at[n] {
                    Some((pi, b)) => match self.int_mode(n) {
                        0 => !now[pi][b],
                        _ => self.eifr & (1 << n) != 0,
                    },
                    None => false,
                };
            if pending {
                ctx.irq.raise(vector);
            } else {
                ctx.irq.clear(vector);
            }
        }
        for (g, &vector) in self.chip.pcint_vec.iter().enumerate() {
            let pending = self.pcicr & (1 << g) != 0 && self.pcifr & (1 << g) != 0;
            if pending {
                ctx.irq.raise(vector);
            } else {
                ctx.irq.clear(vector);
            }
        }
        self.dirty = false;
        self.last_pins = ctx.pins.version();
        self.last_irq = ctx.irq.version();
    }

    fn on_irq_ack(&mut self, vector: u8, _ctx: &mut Ctx) {
        self.dirty = true;
        if let Some(n) = self.chip.int_vec.iter().position(|&v| v == vector) {
            self.eifr &= !(1 << n);
        } else if let Some(g) = self.chip.pcint_vec.iter().position(|&v| v == vector) {
            self.pcifr &= !(1 << g);
        }
    }

    fn reset(&mut self) {
        let n = self.chip.ports.len();
        self.ddr = vec![0; n];
        self.port = vec![0; n];
        self.eicra = 0;
        self.eicrb = 0;
        self.eimsk = 0;
        self.eifr = 0;
        self.pcicr = 0;
        self.pcifr = 0;
        self.pcmsk = [0; 3];
        self.prev = [[false; 8]; MAX_PORTS];
        self.sampled = false;
        self.dirty = true;
    }
}
