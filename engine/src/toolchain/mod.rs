//! GUI-free toolchain backend: locate `arduino-cli`, compile sketches, parse
//! diagnostics, and manage sketch files. See `docs/toolchain.md`.
//!
//! The UI is not wired to this yet, so unused items are allowed for now.
#![allow(dead_code)]

pub mod compile;
pub mod diagnostics;
pub mod locate;
pub mod sketch;

/// FQBN used for the Arduino Uno.
pub const FQBN_UNO: &str = "arduino:avr:uno";
/// FQBN used for the Arduino Mega 2560 (the `mega` board's default CPU is the
/// ATmega2560, so no `:cpu=` option is needed).
pub const FQBN_MEGA2560: &str = "arduino:avr:mega";
/// Core package both boards need.
pub const CORE_AVR: &str = "arduino:avr";

#[cfg(test)]
mod tests;
