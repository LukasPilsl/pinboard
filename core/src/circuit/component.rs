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

/// Behavior of a component: the part model `type` plus that model's own keys (`params`).
/// Unknown keys are rejected by the part model's `parse`, not here (serde cannot combine
/// `deny_unknown_fields` with `flatten`).
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct Behavior {
    #[serde(rename = "type")]
    pub type_name: String,
    #[serde(flatten)]
    pub params: toml::Table,
}

impl Behavior {
    /// Set a numeric key (instance overrides such as a resistor's value).
    pub fn set_f64(&mut self, key: &str, v: f64) {
        self.params.insert(key.into(), toml::Value::Float(v));
    }
    /// Set a string key (e.g. an LED color).
    pub fn set_str(&mut self, key: &str, v: &str) {
        self.params
            .insert(key.into(), toml::Value::String(v.into()));
    }
    pub fn remove(&mut self, key: &str) {
        self.params.remove(key);
    }
}

/// Where a part may be mounted (`[component] mount`). Default `breadboard`: every part that does
/// not say otherwise needs breadboard holes, exactly as before free-standing parts existed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Mount {
    /// Legs go into breadboard holes only.
    #[default]
    Breadboard,
    /// Sits on the canvas ground only (batteries, bench supply); connects through wires.
    Free,
    /// Plugs into breadboard holes or stands on the ground.
    Any,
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
    /// Hide from the palette (wiring helpers such as the jumper).
    #[serde(default)]
    pub hidden: bool,
    /// Mount mode: `breadboard` (default), `free` or `any`.
    #[serde(default)]
    pub mount: Mount,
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

    /// Effective LED forward voltage (explicit value or color default); `None` for non-LEDs.
    pub fn led_forward_voltage_v(&self) -> Option<f64> {
        if self.behavior.type_name != "led" {
            return None;
        }
        super::parts::led::forward_voltage_v(&self.behavior.params)
    }

    /// The pin always joined to `pin` inside the part (pushbutton a1-a2, jumper a-b).
    pub fn internal_partner(&self, pin: &str) -> Option<&str> {
        let i = self.pins.iter().position(|p| p.name == pin)?;
        let model = super::part::parse(self).ok()?;
        model.merged_pins().into_iter().find_map(|(a, b)| {
            let j = if a == i {
                b
            } else if b == i {
                a
            } else {
                return None;
            };
            self.pins.get(j).map(|p| p.name.as_str())
        })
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
        if self.behavior.type_name == "custom" {
            e.push("behavior type 'custom' is not supported yet".into());
        } else if let Err(m) = super::part::parse(self) {
            e.push(m);
        }
        if e.is_empty() {
            Ok(())
        } else {
            Err(e)
        }
    }
}
