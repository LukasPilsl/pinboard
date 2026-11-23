//! Board definition: file format, loader and validation.

use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::Path;

#[derive(Debug)]
pub enum BoardError {
    Io(std::io::Error),
    Parse(toml::de::Error),
    Invalid(Vec<String>),
}

impl std::fmt::Display for BoardError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BoardError::Io(e) => write!(f, "io error: {e}"),
            BoardError::Parse(e) => write!(f, "parse error: {e}"),
            BoardError::Invalid(v) => write!(f, "invalid board: {}", v.join("; ")),
        }
    }
}

impl std::error::Error for BoardError {}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Board {
    pub name: String,
    pub mcu: String,
    pub clock_hz: Option<u32>,
    pub digital_pins: u32,
    pub analog_pins: u32,
    pub uarts: Option<u32>,
    /// Dotted paths of fields with fewer than two sources, e.g. "memory.flash_bytes".
    #[serde(default)]
    pub unverified: Vec<String>,
    pub voltages: Option<Voltages>,
    pub memory: Option<Memory>,
    pub current: Option<Current>,
    pub layout: Option<Layout>,
    #[serde(default)]
    pub pins: Vec<Pin>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Voltages {
    pub operating_v: Option<f64>,
    pub vin_recommended_min_v: Option<f64>,
    pub vin_recommended_max_v: Option<f64>,
    pub vin_limit_min_v: Option<f64>,
    pub vin_limit_max_v: Option<f64>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Memory {
    pub flash_bytes: Option<u32>,
    pub sram_bytes: Option<u32>,
    pub eeprom_bytes: Option<u32>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Current {
    pub per_pin_ma: Option<f64>,
    pub total_ma: Option<f64>,
    #[serde(rename = "3v3_ma")]
    pub v3v3_ma: Option<f64>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Layout {
    pub width_mm: f64,
    pub height_mm: f64,
    #[serde(default)]
    pub headers: Vec<Header>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Header {
    pub name: String,
    pub x_mm: f64,
    pub y_mm: f64,
    pub rows: Option<u32>,
    pub cols: Option<u32>,
    /// Pin names in header order.
    #[serde(default)]
    pub pins: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Pin {
    /// Arduino name, e.g. "D13" or "A0".
    pub name: String,
    /// Arduino digital index (analog pins continue after the digital ones).
    pub digital: u32,
    pub port: String,
    pub bit: u8,
    pub pwm: Option<Pwm>,
    /// Analog channel number (ADC input).
    pub analog: Option<u8>,
    pub uart: Option<Uart>,
    pub spi: Option<String>,
    pub i2c: Option<String>,
    pub ext_interrupt: Option<u8>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Pwm {
    pub timer: u8,
    pub channel: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Uart {
    pub n: u8,
    /// "rx" or "tx".
    pub role: String,
}

impl Board {
    pub fn from_toml_str(s: &str) -> Result<Board, BoardError> {
        let b: Board = toml::from_str(s).map_err(BoardError::Parse)?;
        b.validate()?;
        Ok(b)
    }

    pub fn load(path: impl AsRef<Path>) -> Result<Board, BoardError> {
        let s = std::fs::read_to_string(path).map_err(BoardError::Io)?;
        Self::from_toml_str(&s)
    }

    pub fn is_unverified(&self, field: &str) -> bool {
        self.unverified.iter().any(|u| u == field)
    }

    pub fn validate(&self) -> Result<(), BoardError> {
        let mut errs = Vec::new();
        if self.pins.is_empty() {
            if !self.is_unverified("pins") {
                errs.push("pins list is empty but \"pins\" is not marked unverified".into());
            }
        } else {
            self.validate_pins(&mut errs);
        }
        if errs.is_empty() {
            Ok(())
        } else {
            Err(BoardError::Invalid(errs))
        }
    }

    fn validate_pins(&self, errs: &mut Vec<String>) {
        let mut names = HashSet::new();
        let mut digitals = HashSet::new();
        let mut ports = HashSet::new();
        let mut analog_n = 0;
        for p in &self.pins {
            if !names.insert(p.name.as_str()) {
                errs.push(format!("duplicate pin name {}", p.name));
            }
            if !digitals.insert(p.digital) {
                errs.push(format!("duplicate digital index {}", p.digital));
            }
            if !ports.insert((p.port.as_str(), p.bit)) {
                errs.push(format!("duplicate port/bit P{}{}", p.port, p.bit));
            }
            if let Some(ch) = p.analog {
                analog_n += 1;
                let want = self.digital_pins + u32::from(ch);
                if p.digital != want {
                    errs.push(format!(
                        "analog channel {ch} ({}) must be digital {want}, got {}",
                        p.name, p.digital
                    ));
                }
            } else if p.digital >= self.digital_pins {
                errs.push(format!(
                    "pin {} has digital index {} >= digital_pins {} but no analog channel",
                    p.name, p.digital, self.digital_pins
                ));
            }
        }
        let digital_n = self
            .pins
            .iter()
            .filter(|p| p.digital < self.digital_pins)
            .count() as u32;
        if digital_n != self.digital_pins {
            errs.push(format!(
                "digital pin count {digital_n} != declared {}",
                self.digital_pins
            ));
        }
        if analog_n != self.analog_pins {
            errs.push(format!(
                "analog pin count {analog_n} != declared {}",
                self.analog_pins
            ));
        }
    }
}
