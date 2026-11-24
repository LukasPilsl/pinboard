//! Component definition: `component.toml` format and validation.

use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// LED colors with typical forward voltages (used as defaults).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum LedColor {
    Red,
    Green,
    Yellow,
    Blue,
    White,
}

impl LedColor {
    /// Typical forward voltage in volts.
    pub fn default_forward_voltage_v(self) -> f64 {
        match self {
            LedColor::Red => 2.0,
            LedColor::Yellow => 2.1,
            LedColor::Green => 2.2,
            LedColor::Blue | LedColor::White => 3.0,
        }
    }
}

fn default_max_current_ma() -> f64 {
    20.0
}
fn default_led_series_ohm() -> f64 {
    1.0
}
fn default_true() -> bool {
    true
}
fn default_bounce_ms() -> f64 {
    0.0
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(tag = "type", rename_all = "lowercase", deny_unknown_fields)]
pub enum Behavior {
    Resistor {
        resistance_ohm: f64,
    },
    Led {
        color: LedColor,
        /// Defaults to the color's typical value.
        forward_voltage_v: Option<f64>,
        #[serde(default = "default_max_current_ma")]
        max_current_ma: f64,
        #[serde(default = "default_led_series_ohm")]
        series_resistance_ohm: f64,
    },
    Pushbutton {
        #[serde(default = "default_true")]
        normally_open: bool,
        #[serde(default = "default_bounce_ms")]
        bounce_ms: f64,
    },
    /// Variable resistor with a wiper: pins `a`, `wiper`, `b`; track `resistance_ohm` end to end.
    Potentiometer {
        resistance_ohm: f64,
    },
    /// 0 ohm connection between its two pins.
    Jumper {},
    /// Reserved for a future scripting option; rejected by validation.
    /// Extra keys are dropped before deserializing (see `from_toml_str`).
    Custom {},
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Meta {
    pub name: String,
    pub display_name: String,
    pub category: String,
    #[serde(default)]
    pub description: String,
    pub version: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ComponentPin {
    pub name: String,
    pub x_mm: f64,
    pub y_mm: f64,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Footprint {
    pub width_mm: f64,
    pub height_mm: f64,
    /// Optional icon path relative to the component folder, e.g. `icon.svg`.
    pub svg: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Component {
    pub component: Meta,
    pub pins: Vec<ComponentPin>,
    pub footprint: Footprint,
    pub behavior: Behavior,
}

/// Upper bounds keep values inside what the simulator can represent sanely.
const MAX_RESISTANCE_OHM: f64 = 1e12;
const MAX_CURRENT_MA: f64 = 10_000.0;
const MAX_SERIES_RESISTANCE_OHM: f64 = 1e6;
const MAX_BOUNCE_MS: f64 = 1_000.0;

fn pos(v: f64) -> bool {
    v.is_finite() && v > 0.0
}

impl Component {
    pub fn from_toml_str(s: &str) -> Result<Component, String> {
        let mut raw: toml::Table = s.parse().map_err(|e| format!("parse error: {e}"))?;
        // `custom` is reserved: keep only its `type` so any extra keys yield the
        // clean "not supported yet" validation error, not an unknown-field error.
        if let Some(toml::Value::Table(b)) = raw.get_mut("behavior") {
            if b.get("type").and_then(toml::Value::as_str) == Some("custom") {
                b.retain(|k, _| k == "type");
            }
        }
        let c: Component = toml::Value::Table(raw)
            .try_into()
            .map_err(|e| format!("parse error: {e}"))?;
        c.validate().map_err(|v| v.join("; "))?;
        Ok(c)
    }

    pub fn name(&self) -> &str {
        &self.component.name
    }

    /// Effective LED forward voltage (explicit value or color default).
    pub fn led_forward_voltage_v(&self) -> Option<f64> {
        match &self.behavior {
            Behavior::Led {
                color,
                forward_voltage_v,
                ..
            } => Some(forward_voltage_v.unwrap_or(color.default_forward_voltage_v())),
            _ => None,
        }
    }

    pub fn validate(&self) -> Result<(), Vec<String>> {
        let mut e = Vec::new();
        let m = &self.component;
        for (k, v) in [
            ("name", &m.name),
            ("display_name", &m.display_name),
            ("category", &m.category),
            ("version", &m.version),
        ] {
            if v.trim().is_empty() {
                e.push(format!("component.{k} must not be empty"));
            }
        }
        let mut seen = HashSet::new();
        for p in &self.pins {
            if p.name.trim().is_empty() {
                e.push("pin name must not be empty".into());
            } else if !seen.insert(p.name.as_str()) {
                e.push(format!("duplicate pin name '{}'", p.name));
            }
            if !p.x_mm.is_finite() || !p.y_mm.is_finite() {
                e.push(format!("pin '{}' has non-finite position", p.name));
            }
        }
        if !pos(self.footprint.width_mm) || !pos(self.footprint.height_mm) {
            e.push("footprint width_mm and height_mm must be positive".into());
        }
        let names: Vec<&str> = self.pins.iter().map(|p| p.name.as_str()).collect();
        let n = names.len();
        let count = |want: usize, what: &str, e: &mut Vec<String>| {
            if n != want {
                e.push(format!("{what} needs exactly {want} pins, found {n}"));
            }
        };
        match &self.behavior {
            Behavior::Resistor { resistance_ohm } => {
                count(2, "resistor", &mut e);
                if !pos(*resistance_ohm) {
                    e.push("resistance_ohm must be positive".into());
                } else if *resistance_ohm > MAX_RESISTANCE_OHM {
                    e.push(format!(
                        "resistance_ohm must be at most {MAX_RESISTANCE_OHM:e}"
                    ));
                }
            }
            Behavior::Led {
                forward_voltage_v,
                max_current_ma,
                series_resistance_ohm,
                color,
            } => {
                count(2, "led", &mut e);
                if n == 2 && names != ["anode", "cathode"] {
                    e.push("led pins must be named 'anode' then 'cathode'".into());
                }
                let vf = forward_voltage_v.unwrap_or(color.default_forward_voltage_v());
                if !(0.5..=5.0).contains(&vf) {
                    e.push("forward_voltage_v must be within 0.5..=5.0".into());
                }
                if !pos(*max_current_ma) {
                    e.push("max_current_ma must be positive".into());
                } else if *max_current_ma > MAX_CURRENT_MA {
                    e.push(format!("max_current_ma must be at most {MAX_CURRENT_MA}"));
                }
                if !pos(*series_resistance_ohm) {
                    e.push("series_resistance_ohm must be positive".into());
                } else if *series_resistance_ohm > MAX_SERIES_RESISTANCE_OHM {
                    e.push(format!(
                        "series_resistance_ohm must be at most {MAX_SERIES_RESISTANCE_OHM:e}"
                    ));
                }
            }
            Behavior::Pushbutton { bounce_ms, .. } => {
                // 4 pins: a1-a2 are always connected, b1-b2 are always connected,
                // pressing joins side a to side b.
                count(4, "pushbutton", &mut e);
                if n == 4 && names != ["a1", "a2", "b1", "b2"] {
                    e.push("pushbutton pins must be named a1, a2, b1, b2".into());
                }
                if !bounce_ms.is_finite() || *bounce_ms < 0.0 {
                    e.push("bounce_ms must be >= 0".into());
                } else if *bounce_ms > MAX_BOUNCE_MS {
                    e.push(format!("bounce_ms must be at most {MAX_BOUNCE_MS}"));
                }
            }
            Behavior::Potentiometer { resistance_ohm } => {
                count(3, "potentiometer", &mut e);
                if n == 3 && names != ["a", "wiper", "b"] {
                    e.push("potentiometer pins must be named a, wiper, b".into());
                }
                if !pos(*resistance_ohm) {
                    e.push("resistance_ohm must be positive".into());
                } else if *resistance_ohm > MAX_RESISTANCE_OHM {
                    e.push(format!(
                        "resistance_ohm must be at most {MAX_RESISTANCE_OHM:e}"
                    ));
                }
            }
            Behavior::Jumper {} => count(2, "jumper", &mut e),
            Behavior::Custom {} => e.push("behavior type 'custom' is not supported yet".into()),
        }
        if e.is_empty() {
            Ok(())
        } else {
            Err(e)
        }
    }
}
