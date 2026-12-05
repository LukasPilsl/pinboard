//! Shared rig for the K5 timed-part tests: an Uno MCU running `rjmp .-2`, a circuit with one
//! part wired pin by pin to board pins, and helpers that drive MCU pins at exact bus cycles.
#![allow(dead_code)]
use pinboard_core::board::Board;
use pinboard_core::circuit::component_loader::ComponentLibrary;
use pinboard_core::circuit::{
    BreadboardPreset, BreadboardSpec, Circuit, CircuitSpec, Hole, Node, PlacedComponent, Wire,
};
use pinboard_core::cpu::{Cpu, McuConfig};
use pinboard_core::mcu::Mcu;

pub const HZ: f64 = 16e6;

pub struct Rig {
    pub c: Circuit,
    pub mcu: Mcu,
}

/// Digital pin number of an Uno board pin name `D<n>`.
pub fn dnum(name: &str) -> u8 {
    name[1..].parse().unwrap()
}

/// Build a rig: component `comp` (id `p1`) with `(part pin, board pin)` wires; the rest float.
pub fn rig(comp: &str, wires: &[(&str, &str)]) -> Rig {
    rig_many(&[("p1", comp, wires)])
}

pub type PartWires<'a> = (&'a str, &'a str, &'a [(&'a str, &'a str)]);

pub fn rig_many(parts: &[PartWires]) -> Rig {
    rig_program(parts, &[0xFF, 0xCF], false)
}

/// Like `rig_many` with a program in flash; `gpio` adds the port peripheral (the program can
/// then drive pins and read the circuit's levels).
pub fn rig_program(parts: &[PartWires], flash: &[u8], gpio: bool) -> Rig {
    let root = env!("CARGO_MANIFEST_DIR");
    let board = Board::load(format!("{root}/../boards/uno/board.toml")).unwrap();
    let lib = ComponentLibrary::scan(format!("{root}/../components")).unwrap();
    let mut placed = Vec::new();
    let mut ws = Vec::new();
    let mut row = 1u32;
    for (id, comp, map) in parts {
        let def = lib.get(comp).unwrap();
        let mut holes = Vec::new();
        for p in &def.pins {
            holes.push((0usize, Hole::strip('a', row)));
            if let Some((_, bp)) = map.iter().find(|(pn, _)| *pn == p.name) {
                ws.push(Wire {
                    a: Node::BoardPin((*bp).into()),
                    b: Node::Hole {
                        breadboard: 0,
                        hole: Hole::strip('b', row),
                    },
                });
            }
            row += 1;
        }
        placed.push(PlacedComponent {
            id: (*id).into(),
            component: (*comp).into(),
            holes,
        });
    }
    let spec = CircuitSpec {
        breadboards: vec![BreadboardSpec::new(0, BreadboardPreset::Full)],
        wires: ws,
        components: placed,
    };
    let c = Circuit::build(&board, &lib, &spec).unwrap();
    let mut cpu = Cpu::from_config(McuConfig::atmega328p());
    cpu.load_flash(flash).unwrap();
    cpu.set_sp(0x8FF);
    let periph: Vec<Box<dyn pinboard_core::mcu::Peripheral>> = if gpio {
        vec![Box::new(
            pinboard_core::mcu::gpio::Gpio::new(&board).unwrap(),
        )]
    } else {
        vec![]
    };
    let mcu = Mcu::new(cpu, periph).unwrap();
    Rig { c, mcu }
}

impl Rig {
    pub fn now(&self) -> u64 {
        self.mcu.with_pins(|p| p.now())
    }
    pub fn run(&mut self, cycles: u64) {
        self.c.run_timed(&mut self.mcu, cycles).unwrap();
    }
    /// Run until the bus clock reaches at least `t`.
    pub fn run_to(&mut self, t: u64) {
        let n = t.saturating_sub(self.now());
        self.run(n);
    }
    /// Drive a digital pin (output) right now.
    pub fn set(&mut self, pin: u8, level: bool) {
        self.mcu.with_pins(|p| p.set_mcu(pin, true, level, false));
    }
    pub fn release(&mut self, pin: u8) {
        self.mcu.with_pins(|p| p.set_mcu(pin, false, false, false));
    }
    /// Level the MCU reads on `pin`.
    pub fn read(&self, pin: u8) -> bool {
        self.mcu.with_pins(|p| p.read_pin(pin))
    }
    /// Pulse `pin` high for `cycles` cycles starting now, then low.
    pub fn pulse(&mut self, pin: u8, cycles: u64) {
        self.set(pin, true);
        self.run(cycles);
        self.set(pin, false);
    }
    pub fn out(&self, id: &str, name: &str) -> f64 {
        self.c.state().unwrap().part_outputs[id][name]
    }
    /// Run `cycles` in `step`-cycle calls and record the transitions of MCU input `pin`
    /// (bus time, new level).
    pub fn watch(&mut self, pin: u8, cycles: u64, step: u64) -> Vec<(u64, bool)> {
        let end = self.now() + cycles;
        let mut last = self.read(pin);
        let mut v = Vec::new();
        while self.now() < end {
            self.run(step);
            let l = self.read(pin);
            if l != last {
                v.push((self.now(), l));
                last = l;
            }
        }
        v
    }
}
