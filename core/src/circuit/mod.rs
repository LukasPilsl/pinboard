//! Circuit layer (GUI-free): breadboard model, net calculation, grid placement, components,
//! and the DC solver that couples them to MCU pins.
pub mod breadboard;
#[allow(clippy::module_inception)]
pub mod circuit;
pub mod component;
pub mod component_loader;
pub mod grid;
pub mod netlist;
pub mod part;
pub mod parts;
pub mod solver;
pub mod timed;

pub use breadboard::{
    Breadboard, BreadboardId, BreadboardPreset, BreadboardSpec, Hole, Polarity, RailSide,
};
pub use circuit::{Circuit, CircuitError, CircuitSpec, CircuitState, PlacedComponent};
pub use grid::{GridError, GridPos, Workspace, PITCH_MM};
pub use netlist::{Netlist, NetlistError, NetlistSpec, Node, PinRef, Pinned, Wire};
pub use solver::{Element, Solution, SolveError, SolverOptions};
pub use timed::RunError;
