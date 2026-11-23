//! Board definition: file format, loader and validation.

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::Path;

/// Non-`[[pins]]` names allowed in `layout.headers[].pins`. `D<n>` and `A<n>` must name a `[[pins]]` entry.
const HEADER_SIGNALS: &[&str] = &[
    "NC", "GND", "5V", "3V3", "VIN", "IOREF", "RESET", "AREF", "SCL", "SDA",
];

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

/// Field paths of `Board` that may be listed in `unverified` (besides `pins.<name>.<field>`).
const BOARD_FIELD_PATHS: &[&str] = &[
    "name",
    "mcu",
    "clock_hz",
    "digital_pins",
    "analog_pins",
    "uarts",
    "pins",
    "voltages",
    "voltages.operating_v",
    "voltages.vin_recommended_min_v",
    "voltages.vin_recommended_max_v",
    "voltages.vin_limit_min_v",
    "voltages.vin_limit_max_v",
    "memory",
    "memory.flash_bytes",
    "memory.sram_bytes",
    "memory.eeprom_bytes",
    "current",
    "current.per_pin_ma",
    "current.total_ma",
    "current.3v3_ma",
    "layout",
    "layout.width_mm",
    "layout.height_mm",
    "layout.headers",
];

/// Field paths of `Pin` that may follow `pins.<name>.` in `unverified`.
const PIN_FIELD_PATHS: &[&str] = &[
    "name",
    "digital",
    "port",
    "bit",
    "pwm",
    "pwm.timer",
    "pwm.channel",
    "analog",
    "uart",
    "uart.n",
    "uart.role",
    "spi",
    "i2c",
    "ext_interrupt",
];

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
    /// AVR port letter, "A" to "L" (uppercase).
    pub port: String,
    /// Bit within the port, 0 to 7.
    pub bit: u8,
    pub pwm: Option<Pwm>,
    /// Analog channel number (ADC input).
    pub analog: Option<u8>,
    pub uart: Option<Uart>,
    pub spi: Option<SpiFunction>,
    pub i2c: Option<I2cFunction>,
    pub ext_interrupt: Option<u8>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Pwm {
    pub timer: u8,
    pub channel: PwmChannel,
}

/// Timer output channel: `channel = "A"`, `"B"` or `"C"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum PwmChannel {
    A,
    B,
    C,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Uart {
    /// UART index, must be below the board's `uarts`.
    pub n: u8,
    pub role: UartRole,
}

/// `role = "rx"` or `"tx"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum UartRole {
    Rx,
    Tx,
}

/// SPI signal: `spi = "mosi"`, `"miso"`, `"sck"` or `"ss"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SpiFunction {
    Mosi,
    Miso,
    Sck,
    Ss,
}

/// I2C signal: `i2c = "sda"` or `"scl"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum I2cFunction {
    Sda,
    Scl,
}

/// `D<n>` or `A<n>` (digits only), the names of `[[pins]]` entries.
fn is_arduino_pin_name(n: &str) -> bool {
    let mut chars = n.chars();
    matches!(chars.next(), Some('D') | Some('A'))
        && !n[1..].is_empty()
        && n[1..].chars().all(|c| c.is_ascii_digit())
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
        for u in &self.unverified {
            if !self.is_known_field_path(u) {
                errs.push(format!(
                    "unverified entry {u:?} is not a known field path of this board"
                ));
            }
        }
        if self.pins.is_empty() {
            if !self.is_unverified("pins") {
                errs.push("pins list is empty but \"pins\" is not marked unverified".into());
            }
        } else {
            self.validate_pins(&mut errs);
        }
        self.validate_headers(&mut errs);
        if errs.is_empty() {
            Ok(())
        } else {
            Err(BoardError::Invalid(errs))
        }
    }

    /// True if `u` is a `Board` field path, or `pins.<existing pin name>.<Pin field path>`.
    fn is_known_field_path(&self, u: &str) -> bool {
        if BOARD_FIELD_PATHS.contains(&u) {
            return true;
        }
        match u
            .strip_prefix("pins.")
            .and_then(|rest| rest.split_once('.'))
        {
            Some((name, field)) => {
                PIN_FIELD_PATHS.contains(&field) && self.pins.iter().any(|p| p.name == name)
            }
            None => false,
        }
    }

    /// Header `pins` (names in header order, see docs/board-format.md). Checked only for headers that list pins.
    /// When any header lists pins, every `[[pins]]` name must appear in exactly one header.
    fn validate_headers(&self, errs: &mut Vec<String>) {
        let Some(layout) = &self.layout else {
            return;
        };
        let pin_names: HashSet<&str> = self.pins.iter().map(|p| p.name.as_str()).collect();
        let mut owner: HashMap<&str, &str> = HashMap::new();
        let mut any_listed = false;
        for h in &layout.headers {
            if h.pins.is_empty() {
                continue;
            }
            any_listed = true;
            match (h.rows, h.cols) {
                (Some(r), Some(c)) => {
                    let want = (r as usize).checked_mul(c as usize);
                    if want != Some(h.pins.len()) {
                        let shown = want.map_or_else(|| "overflow".to_string(), |w| w.to_string());
                        errs.push(format!(
                            "header {} lists {} pins but rows x cols = {}",
                            h.name,
                            h.pins.len(),
                            shown
                        ));
                    }
                }
                _ => errs.push(format!(
                    "header {} lists pins but rows and cols are not both set",
                    h.name
                )),
            }
            for n in &h.pins {
                if is_arduino_pin_name(n) {
                    if !pin_names.contains(n.as_str()) {
                        errs.push(format!("unknown pin name {n} in header {}", h.name));
                    } else if let Some(prev) = owner.insert(n.as_str(), h.name.as_str()) {
                        if prev == h.name {
                            errs.push(format!("duplicate pin name {n} in header {}", h.name));
                        } else {
                            errs.push(format!("pin {n} appears in headers {prev} and {}", h.name));
                        }
                    }
                } else if !HEADER_SIGNALS.contains(&n.as_str()) {
                    errs.push(format!(
                        "header {} pin name {n} is not an allowed name",
                        h.name
                    ));
                }
            }
        }
        if any_listed {
            for p in &self.pins {
                if !owner.contains_key(p.name.as_str()) {
                    errs.push(format!("pin {} is not listed in any header", p.name));
                }
            }
        }
    }

    fn validate_pins(&self, errs: &mut Vec<String>) {
        let mut names = HashSet::new();
        let mut digitals = HashSet::new();
        let mut ports = HashSet::new();
        let mut analog_n = 0;
        let uarts = self.uarts.unwrap_or(0);
        for p in &self.pins {
            if !names.insert(p.name.as_str()) {
                errs.push(format!("duplicate pin name {}", p.name));
            }
            if !digitals.insert(p.digital) {
                errs.push(format!("duplicate digital index {}", p.digital));
            }
            let port_ok = p.port.len() == 1 && matches!(p.port.as_bytes()[0], b'A'..=b'L');
            if !port_ok {
                errs.push(format!(
                    "pin {} port {:?} must be one uppercase letter A-L",
                    p.name, p.port
                ));
            }
            if p.bit > 7 {
                errs.push(format!("pin {} bit {} must be 0-7", p.name, p.bit));
            }
            if !ports.insert((p.port.as_str(), p.bit)) {
                errs.push(format!("duplicate port/bit P{}{}", p.port, p.bit));
            }
            if let Some(u) = &p.uart {
                if u32::from(u.n) >= uarts {
                    errs.push(format!(
                        "pin {} uart.n {} must be below uarts {uarts}",
                        p.name, u.n
                    ));
                }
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
