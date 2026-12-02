//! Part model contract: how a component type becomes solver elements, inputs and outputs.
//! Models live in `parts/<type>.rs` and are registered automatically by `core/build.rs`.
use super::component::Component;
use super::solver::{Element, Solution, SolverOptions};
use serde::de::DeserializeOwned;
use std::collections::BTreeMap;

/// Live input values of a placed part, by input name.
pub type Inputs = BTreeMap<String, f64>;
/// Output values of a placed part after a solve, by output name (e.g. `brightness`).
pub type Outputs = BTreeMap<String, f64>;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum InputKind {
    /// 0 or 1, held while a gesture lasts (pushbutton).
    Momentary,
    /// 0 or 1, stays (switch).
    Toggle,
    /// 0..=1.
    Slider,
    /// Integer 0..n.
    Choice(u32),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InputSpec {
    pub name: &'static str,
    pub kind: InputKind,
    pub default: f64,
}

impl InputSpec {
    /// Coerce an external value into this input's domain. Non-finite values give the default.
    pub fn sanitize(&self, v: f64) -> f64 {
        if !v.is_finite() {
            return self.default;
        }
        match self.kind {
            InputKind::Momentary | InputKind::Toggle => f64::from(u8::from(v >= 0.5)),
            InputKind::Slider => v.clamp(0.0, 1.0),
            InputKind::Choice(n) => v.round().clamp(0.0, f64::from(n.saturating_sub(1))),
        }
    }
}

pub trait PartModel: Send {
    /// Inputs this part reacts to (empty for passive parts).
    fn inputs(&self) -> &'static [InputSpec] {
        &[]
    }
    /// Pin index pairs whose nets are always joined (jumper, button sides).
    fn merged_pins(&self) -> Vec<(usize, usize)> {
        Vec::new()
    }
    /// True if the part's legs may sit on different breadboards (jumper wires).
    fn spans_breadboards(&self) -> bool {
        false
    }
    /// Add the solver elements for this part. `nodes` has the dense node of each pin in
    /// definition order. The first element's current is the part's reported current.
    fn stamp(&self, nodes: &[usize], inp: &Inputs, o: &SolverOptions, out: &mut Vec<Element>);
    /// Fill output values after a solve. `ma` is the current of the first stamped element.
    fn outputs(&self, _ma: f64, _nodes: &[usize], _sol: &Solution, _out: &mut Outputs) {}
}

/// Parses a `[behavior]` table into a model.
pub type ParseFn = fn(&toml::Table, &Component) -> Result<Box<dyn PartModel>, String>;

/// A registered part type. `parse` validates the `[behavior]` keys (rejecting unknown ones, since
/// `Behavior` itself accepts any key) and the component's pins, and returns the model.
pub struct PartType {
    pub type_name: &'static str,
    pub parse: ParseFn,
}

/// Look up a registered part type.
pub fn find(type_name: &str) -> Option<&'static PartType> {
    super::parts::PARTS
        .iter()
        .copied()
        .find(|p| p.type_name == type_name)
}

/// Build the model for a component (validates its behavior).
pub fn parse(c: &Component) -> Result<Box<dyn PartModel>, String> {
    let b = &c.behavior;
    let t = find(&b.type_name).ok_or_else(|| {
        format!(
            "unknown variant `{}`: no part model with this type is registered",
            b.type_name
        )
    })?;
    (t.parse)(&b.params, c)
}

/// Deserialize a part's `[behavior]` keys (without `type`) into a `deny_unknown_fields` struct.
pub fn params<T: DeserializeOwned>(t: &toml::Table) -> Result<T, String> {
    toml::Value::Table(t.clone())
        .try_into()
        .map_err(|e: toml::de::Error| e.message().to_string())
}

/// Index of the pin called `name`.
pub fn pin_index(c: &Component, name: &str) -> Result<usize, String> {
    c.pins
        .iter()
        .position(|p| p.name == name)
        .ok_or_else(|| format!("component {} has no pin {name}", c.name()))
}

/// Require exactly `names` as the pin list, in order.
pub fn require_pins(c: &Component, what: &str, names: &[&str]) -> Result<(), String> {
    let have: Vec<&str> = c.pins.iter().map(|p| p.name.as_str()).collect();
    if have.len() != names.len() {
        return Err(format!(
            "{what} needs exactly {} pins, found {}",
            names.len(),
            have.len()
        ));
    }
    if have != names {
        return Err(format!("{what} pins must be named {}", names.join(", ")));
    }
    Ok(())
}

/// Require a pin count only (names free).
pub fn require_pin_count(c: &Component, what: &str, n: usize) -> Result<(), String> {
    if c.pins.len() != n {
        return Err(format!(
            "{what} needs exactly {n} pins, found {}",
            c.pins.len()
        ));
    }
    Ok(())
}

/// `v` must be finite, > 0 and at most `max`.
pub fn positive(name: &str, v: f64, max: f64) -> Result<(), String> {
    if !(v.is_finite() && v > 0.0) {
        Err(format!("{name} must be positive"))
    } else if v > max {
        Err(format!("{name} must be at most {max:e}"))
    } else {
        Ok(())
    }
}
