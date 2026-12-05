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

    // ---- K5: parts that observe or generate pin timing (docs/circuit.md, "K5") ----
    // All defaults are no-ops, so an ordinary part costs nothing. Times are absolute MCU bus
    // cycles (`PinBus::now`, 16 MHz); a part keeps its own state and `stamp` reads it.

    /// True if the part is a timed part (it gets `observe`, `advance`, `next_event`, `fire`).
    fn timed_capable(&self) -> bool {
        false
    }
    /// True while the part needs the timed run loop (edge replay and exact event stops).
    /// Evaluated after every input change and every service; a part that is idle may say false.
    fn timed_now(&self, _inp: &Inputs) -> bool {
        self.timed_capable()
    }
    /// Instance id, once at build (for seeding, e.g. contact bounce).
    fn timed_init(&mut self, _id: &str) {}
    /// An input changed to `value` (already sanitized) at bus cycle `t`.
    fn on_input(&mut self, _name: &str, _value: f64, _t: u64) {}
    /// Net voltages of the part's pins (definition order, `None` = floating) after a solve at
    /// bus cycle `t`; `vcc` is the logic supply. Return true if the part's drive state (what
    /// `stamp` emits) changed, which makes the loop re-solve and observe again.
    fn observe(&mut self, _volts: &[Option<f64>], _vcc: f64, _t: u64) -> bool {
        false
    }
    /// Time moved to `t` (called before `observe` and at the end of each service).
    fn advance(&mut self, _t: u64) {}
    /// Absolute cycle of the next scheduled output change, if any.
    fn next_event(&self) -> Option<u64> {
        None
    }
    /// Shortest delay (cycles) between a pin edge the part observes and the output change it
    /// schedules in response (HC-SR04: trigger fall to echo rise). The timed loop never runs the
    /// MCU further than this in one step, so the change is known before the MCU passes its cycle
    /// and the outcome does not depend on how a run is split into calls.
    fn min_event_latency(&self) -> Option<u64> {
        None
    }
    /// Execute every scheduled change due at or before `t`. Return true if the drive state changed.
    fn fire(&mut self, _t: u64) -> bool {
        false
    }
    /// Outputs that change with time rather than with a solve (servo angle); merged into the
    /// published part outputs after every solve and service.
    fn timed_outputs(&self, _out: &mut Outputs) {}
}

/// Digital level of a net voltage with hysteresis: high at or above 0.6 `vcc`, low at or below
/// 0.3 `vcc`, `prev` in between and while floating.
pub fn schmitt(prev: bool, v: Option<f64>, vcc: f64) -> bool {
    match v {
        Some(x) if x >= 0.6 * vcc => true,
        Some(x) if x <= 0.3 * vcc => false,
        _ => prev,
    }
}

/// Supply voltage of a part: `v(vcc) - v(gnd)` from the observed net voltages, falling back to
/// the board's logic level `board_vcc` while a pin floats. Logic thresholds and output levels of
/// a part follow its own supply, not the board's.
pub fn supply_of(v: &[Option<f64>], vcc: usize, gnd: usize, board_vcc: f64) -> f64 {
    match v[vcc] {
        Some(x) => (x - v[gnd].unwrap_or(0.0)).max(0.0),
        None => board_vcc,
    }
}

/// Mix of an instance id into a 64-bit seed (FNV-1a), for deterministic per-part randomness.
pub fn seed_of(id: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in id.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

/// SplitMix64 step: small deterministic generator for part models.
pub fn next_rand(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// CPU clock the timed parts' cycle times refer to (the Arduino boards run at 16 MHz).
pub const CLOCK_HZ: f64 = 16e6;
/// Cycles in `us` microseconds, rounded to the nearest cycle.
pub fn us_to_cycles(us: f64) -> u64 {
    (us * CLOCK_HZ / 1e6).round().max(0.0) as u64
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
