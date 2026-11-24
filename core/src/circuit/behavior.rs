//! Maps component definitions to electrical models for the solver.
use super::component::{Behavior, Component};
use super::solver::{Element, SolverOptions};

/// Electrical model of a placed component (pins in definition order, except where noted).
#[derive(Debug, Clone, PartialEq)]
pub enum Kind {
    /// Pins 0 and 1.
    Resistor { ohm: f64 },
    /// `anode`, `cathode` looked up by name.
    Led {
        anode: usize,
        cathode: usize,
        vf: f64,
        rs: f64,
        max_ma: f64,
    },
    /// Pin indices of a1, a2, b1, b2. Pressing joins side a to side b.
    Button {
        a1: usize,
        a2: usize,
        b1: usize,
        b2: usize,
        normally_open: bool,
    },
    /// Pin indices of a, wiper, b; `ohm` end to end. Wiper position 0 = at a, 1 = at b.
    Pot {
        a: usize,
        w: usize,
        b: usize,
        ohm: f64,
    },
    /// Pins 0 and 1, merged before solving.
    Jumper,
}

fn pin_index(c: &Component, name: &str) -> Result<usize, String> {
    c.pins
        .iter()
        .position(|p| p.name == name)
        .ok_or_else(|| format!("component {} has no pin {name}", c.name()))
}

/// Smallest track segment of a potentiometer (wiper contact resistance).
const POT_MIN_OHM: f64 = 0.01;

/// Resolve a component's behavior; errors are human-readable.
pub fn kind_of(c: &Component) -> Result<Kind, String> {
    match &c.behavior {
        Behavior::Resistor { resistance_ohm } => {
            if c.pins.len() < 2 {
                return Err(format!("{} needs 2 pins", c.name()));
            }
            Ok(Kind::Resistor {
                ohm: *resistance_ohm,
            })
        }
        Behavior::Led {
            max_current_ma,
            series_resistance_ohm,
            ..
        } => Ok(Kind::Led {
            anode: pin_index(c, "anode")?,
            cathode: pin_index(c, "cathode")?,
            vf: c.led_forward_voltage_v().unwrap_or(2.0),
            rs: *series_resistance_ohm,
            max_ma: *max_current_ma,
        }),
        Behavior::Pushbutton { normally_open, .. } => Ok(Kind::Button {
            a1: pin_index(c, "a1")?,
            a2: pin_index(c, "a2")?,
            b1: pin_index(c, "b1")?,
            b2: pin_index(c, "b2")?,
            normally_open: *normally_open,
        }),
        Behavior::Potentiometer { resistance_ohm } => Ok(Kind::Pot {
            a: pin_index(c, "a")?,
            w: pin_index(c, "wiper")?,
            b: pin_index(c, "b")?,
            ohm: *resistance_ohm,
        }),
        Behavior::Jumper {} => {
            if c.pins.len() < 2 {
                return Err(format!("{} needs 2 pins", c.name()));
            }
            Ok(Kind::Jumper)
        }
        Behavior::Custom {} => Err("custom behavior not supported".into()),
    }
}

impl Kind {
    /// Pin index pairs whose nets are always joined (jumper, button sides).
    pub fn merged_pins(&self) -> Vec<(usize, usize)> {
        match self {
            Kind::Jumper => vec![(0, 1)],
            Kind::Button { a1, a2, b1, b2, .. } => vec![(*a1, *a2), (*b1, *b2)],
            _ => Vec::new(),
        }
    }

    /// Solver elements for this component, given dense node indices per pin. `position` is the
    /// 0..=1 wiper position of a potentiometer.
    pub fn elements(
        &self,
        node: &[usize],
        pressed: bool,
        position: f64,
        o: &SolverOptions,
    ) -> Vec<Element> {
        if let Kind::Pot { a, w, b, ohm } = self {
            let p = if position.is_finite() {
                position.clamp(0.0, 1.0)
            } else {
                0.5
            };
            return vec![
                Element::Resistor {
                    a: node[*a],
                    b: node[*w],
                    ohm: (p * ohm).max(POT_MIN_OHM),
                },
                Element::Resistor {
                    a: node[*w],
                    b: node[*b],
                    ohm: ((1.0 - p) * ohm).max(POT_MIN_OHM),
                },
            ];
        }
        self.element(node, pressed, o).into_iter().collect()
    }

    /// Solver element for this component, given dense node indices per pin.
    pub fn element(&self, node: &[usize], pressed: bool, o: &SolverOptions) -> Option<Element> {
        match self {
            Kind::Resistor { ohm } => Some(Element::Resistor {
                a: node[0],
                b: node[1],
                ohm: *ohm,
            }),
            Kind::Led {
                anode,
                cathode,
                vf,
                rs,
                ..
            } => Some(Element::Led {
                anode: node[*anode],
                cathode: node[*cathode],
                vf: *vf,
                rs: *rs,
            }),
            Kind::Button {
                a1,
                b1,
                normally_open,
                ..
            } => {
                let closed = pressed == *normally_open;
                Some(Element::Resistor {
                    a: node[*a1],
                    b: node[*b1],
                    ohm: if closed {
                        o.button_closed_ohm
                    } else {
                        o.button_open_ohm
                    },
                })
            }
            Kind::Jumper | Kind::Pot { .. } => None,
        }
    }
}
