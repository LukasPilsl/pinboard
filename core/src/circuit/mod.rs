//! Circuit layer (GUI-free): breadboard model, net calculation, grid placement and components.
pub mod breadboard;
pub mod component;
pub mod component_loader;
pub mod grid;
pub mod netlist;

pub use breadboard::{Breadboard, Hole, Polarity, RailSide};
pub use grid::{GridError, GridPos, Workspace, PITCH_MM};
pub use netlist::{Netlist, NetlistError, NetlistSpec, Node, PinRef, Pinned};
