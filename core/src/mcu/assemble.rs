//! Build a fully assembled [`Mcu`] (CPU + every peripheral) for a [`Board`].
use super::adc::{Adc, AdcVariant};
use super::gpio::{Gpio, GpioError};
use super::spi::{Spi, SpiBus};
use super::timer16::{Chip, Timer16};
use super::timer8::{Timer8, Variant};
use super::twi::{Twi, TwiBus};
use super::usart::{Usart, UsartHandle, UsartVariant};
use super::{regmap_atmega2560 as m2560, regmap_atmega328p as m328};
use super::{Mcu, McuError, Peripheral};
use crate::board::Board;
use crate::cpu::Cpu;
use crate::hex;
use std::fmt;

/// Knobs for [`mcu_for_board`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct McuOptions {
    /// AREF pin voltage (Arduino default: 5.0).
    pub aref: f32,
    /// AVCC voltage (Arduino default: 5.0).
    pub avcc: f32,
}

impl Default for McuOptions {
    fn default() -> Self {
        McuOptions {
            aref: 5.0,
            avcc: 5.0,
        }
    }
}

/// Host-side handles of the assembled peripherals.
pub struct McuHandles {
    /// USART handles by index (1 on the ATmega328P, 4 on the ATmega2560).
    pub usarts: Vec<UsartHandle>,
    /// Attach SPI devices here.
    pub spi: SpiBus,
    /// Attach I2C devices here.
    pub twi: TwiBus,
}

#[derive(Debug)]
pub enum AssembleError {
    UnsupportedMcu(String),
    Cpu(String),
    Gpio(GpioError),
    Mcu(McuError),
    Hex(String),
}

impl fmt::Display for AssembleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AssembleError::UnsupportedMcu(m) => write!(f, "unsupported MCU {m:?}"),
            AssembleError::Cpu(e) => write!(f, "cpu: {e}"),
            AssembleError::Gpio(e) => write!(f, "gpio: {e}"),
            AssembleError::Mcu(e) => write!(f, "mcu: {e}"),
            AssembleError::Hex(e) => write!(f, "hex: {e}"),
        }
    }
}
impl std::error::Error for AssembleError {}

/// Build the MCU for `board.mcu` ("ATmega328P" or "ATmega2560").
pub fn mcu_for_board(board: &Board, opts: McuOptions) -> Result<(Mcu, McuHandles), AssembleError> {
    let mega = match board.mcu.as_str() {
        "ATmega328P" => false,
        "ATmega2560" => true,
        other => return Err(AssembleError::UnsupportedMcu(other.to_string())),
    };
    let cpu = Cpu::new(board).map_err(|e| AssembleError::Cpu(e.to_string()))?;
    let gpio = Gpio::new(board).map_err(AssembleError::Gpio)?;

    let mut periph: Vec<Box<dyn Peripheral>> = vec![Box::new(gpio)];
    let (v8, chip, uv, av) = if mega {
        (
            Variant::Atmega2560,
            Chip::Atmega2560,
            UsartVariant::Atmega2560,
            AdcVariant::Atmega2560,
        )
    } else {
        (
            Variant::Atmega328p,
            Chip::Atmega328p,
            UsartVariant::Atmega328p,
            AdcVariant::Atmega328p,
        )
    };
    periph.push(Box::new(Timer8::timer0(v8)));
    periph.push(Box::new(Timer8::timer2(v8)));
    for t in Timer16::all(chip) {
        periph.push(Box::new(t));
    }
    let mut usarts = Vec::new();
    for i in 0..(if mega { 4 } else { 1 }) {
        let (u, h) = Usart::new_with_handle(i, uv);
        periph.push(Box::new(u));
        usarts.push(h);
    }
    periph.push(Box::new(Adc::new(av, opts.aref, opts.avcc)));
    let spi = SpiBus::new();
    let twi = TwiBus::new();
    let (spi_vec, twi_vec) = if mega {
        (m2560::VEC_SPI_STC, m2560::VEC_TWI)
    } else {
        (m328::VEC_SPI_STC, m328::VEC_TWI)
    };
    periph.push(Box::new(Spi::new(spi.clone(), spi_vec)));
    periph.push(Box::new(Twi::new(twi.clone(), twi_vec)));

    let mcu = Mcu::new(cpu, periph).map_err(AssembleError::Mcu)?;
    Ok((mcu, McuHandles { usarts, spi, twi }))
}

impl Mcu {
    /// Parse Intel HEX `text` and load it into flash.
    pub fn load_hex(&mut self, text: &str) -> Result<(), AssembleError> {
        let bytes = hex::load(text).map_err(|e| AssembleError::Hex(format!("{e:?}")))?;
        self.cpu
            .load_flash(&bytes)
            .map_err(|e| AssembleError::Hex(format!("{e:?}")))
    }
}
