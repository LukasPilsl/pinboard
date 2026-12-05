//! Unit-test-only timed parts (compiled for `cfg(test)` only, see `core/build.rs`) that pin the
//! timed loop's edge cases: the order of an edge and a part event at the same cycle, a part
//! whose `fire` never clears its event, and a cascade that never settles.
use crate::circuit::component::Component;
use crate::circuit::part::{
    self, InputKind, InputSpec, Inputs, Outputs, PartModel, PartType,
};
use crate::circuit::solver::{Element, SolverOptions};
use crate::circuit::timed::RunError;
use serde::Deserialize;

pub static PART: PartType = PartType {
    type_name: "test_timed",
    parse,
};

const INPUTS: &[InputSpec] = &[InputSpec {
    name: "arm",
    kind: InputKind::Choice(1 << 20),
    default: 0.0,
}];

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Params {
    /// `order`, `stuck` or `cascade`.
    mode: String,
}

struct T {
    mode: String,
    a: usize,
    armed: Option<u64>,
    /// Cycle the event was armed for; a rising level observed at exactly this cycle is recorded.
    target: u64,
    seq: u32,
    obs_high_seq: u32,
    fire_seq: u32,
    high: bool,
}

fn parse(t: &toml::Table, c: &Component) -> Result<Box<dyn PartModel>, String> {
    let p: Params = part::params(t)?;
    part::require_pins(c, "test_timed", &["a"])?;
    Ok(Box::new(T {
        mode: p.mode,
        a: part::pin_index(c, "a")?,
        armed: None,
        target: u64::MAX,
        seq: 0,
        obs_high_seq: 0,
        fire_seq: 0,
        high: false,
    }))
}

impl PartModel for T {
    fn inputs(&self) -> &'static [InputSpec] {
        INPUTS
    }
    fn timed_capable(&self) -> bool {
        true
    }
    fn stamp(&self, _: &[usize], _: &Inputs, _: &SolverOptions, _: &mut Vec<Element>) {}
    fn on_input(&mut self, _name: &str, value: f64, _t: u64) {
        self.armed = Some(value as u64);
        self.target = value as u64;
    }
    fn observe(&mut self, v: &[Option<f64>], _vcc: f64, t: u64) -> bool {
        if self.mode == "cascade" {
            return true;
        }
        let level = v[self.a].is_some_and(|x| x >= 2.5);
        if level && !self.high && t == self.target {
            self.seq += 1;
            self.obs_high_seq = self.seq;
        }
        self.high = level;
        false
    }
    fn next_event(&self) -> Option<u64> {
        match self.mode.as_str() {
            "stuck" => Some(1),
            _ => self.armed,
        }
    }
    fn fire(&mut self, t: u64) -> bool {
        if self.mode == "stuck" {
            return false; // never clears its event
        }
        if self.armed.is_some_and(|a| a <= t) {
            self.armed = None;
            self.seq += 1;
            self.fire_seq = self.seq;
        }
        false
    }
    fn timed_outputs(&self, out: &mut Outputs) {
        out.insert("obs_high_seq".into(), f64::from(self.obs_high_seq));
        out.insert("fire_seq".into(), f64::from(self.fire_seq));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::Board;
    use crate::circuit::component_loader::ComponentLibrary;
    use crate::circuit::{
        BreadboardPreset, BreadboardSpec, Circuit, CircuitSpec, Hole, Node, PlacedComponent, Wire,
    };
    use crate::cpu::{Cpu, McuConfig};
    use crate::mcu::gpio::Gpio;
    use crate::mcu::Mcu;

    /// `rjmp .-2`: the MCU idles and never touches a pin.
    const IDLE: [u8; 2] = [0xFF, 0xCF];
    /// `sbi DDRD,2; loop: sbi PIND,2 (toggles PD2); rjmp loop`: PD2 toggles every 4 cycles.
    const TOGGLE: [u8; 6] = [0x52, 0x9A, 0x4A, 0x9A, 0xFE, 0xCF];

    fn rig(mode: &str, flash: &[u8]) -> (Circuit, Mcu) {
        let root = env!("CARGO_MANIFEST_DIR");
        let board = Board::load(format!("{root}/../boards/uno/board.toml")).unwrap();
        let mut lib = ComponentLibrary::default();
        lib.insert(
            Component::from_toml_str(&format!(
                "[component]\nname='tt'\ndisplay_name='T'\ncategory='c'\nversion='1'\n\
                 [[pins]]\nname='a'\nx_mm=0.0\ny_mm=0.0\n\
                 [footprint]\nwidth_mm=2.54\nheight_mm=2.54\n\
                 [behavior]\ntype='test_timed'\nmode='{mode}'\n"
            ))
            .unwrap(),
        );
        let spec = CircuitSpec {
            breadboards: vec![BreadboardSpec::new(0, BreadboardPreset::Full)],
            wires: vec![Wire {
                a: Node::BoardPin("D2".into()),
                b: Node::Hole {
                    breadboard: 0,
                    hole: Hole::strip('b', 1),
                },
            }],
            components: vec![PlacedComponent {
                id: "p1".into(),
                component: "tt".into(),
                holes: vec![(0, Hole::strip('a', 1))],
            }],
        };
        let c = Circuit::build(&board, &lib, &spec).unwrap();
        let mut cpu = Cpu::from_config(McuConfig::atmega328p());
        cpu.load_flash(flash).unwrap();
        cpu.set_sp(0x8FF);
        (c, Mcu::new(cpu, vec![Box::new(Gpio::new(&board).unwrap())]).unwrap())
    }

    /// An MCU edge and a part event stamped at the same cycle: the edge is replayed first, so
    /// the part sees the new level before its event fires (`te <= x` in `Circuit::service`).
    #[test]
    fn equal_timestamp_edges_come_before_events() {
        // Learn the cycle of the first rising edge of PD2 (the program is deterministic).
        let (_, mut probe) = rig("order", &TOGGLE);
        probe.with_pins(|p| p.set_edge_log(true));
        probe.run_cycles(40).unwrap();
        let edges = probe.with_pins(|p| p.take_edges());
        let rise = edges
            .into_iter()
            .find(|e| e.pin == 2 && e.state.output && e.state.out_level)
            .expect("PD2 rises")
            .at;
        // The MCU runs ahead on its own (edges logged, not yet serviced); then an event is armed
        // for exactly the rising edge's cycle and the loop replays both.
        let (mut c, mut mcu) = rig("order", &TOGGLE);
        mcu.with_pins(|p| p.set_edge_log(true));
        mcu.run_cycles(40).unwrap();
        c.set_input("p1", "arm", rise as f64).unwrap();
        c.run_timed(&mut mcu, 10).unwrap();
        let o = &c.state().unwrap().part_outputs["p1"];
        assert!(o["obs_high_seq"] > 0.0 && o["fire_seq"] > 0.0, "{o:?}");
        assert!(
            o["obs_high_seq"] < o["fire_seq"],
            "edge must be observed before the same-cycle event fires: {o:?}"
        );
    }

    /// A part whose `fire` never clears its event ends the run with an error, never a hang.
    #[test]
    fn stuck_event_is_an_error_not_a_hang() {
        let (mut c, mut mcu) = rig("stuck", &IDLE);
        let r = c.run_timed(&mut mcu, 1000);
        assert!(matches!(r, Err(RunError::StuckEvent { .. })), "{r:?}");
        assert!(r.unwrap_err().to_string().contains("never clears"));
    }

    /// A cascade that keeps changing the drive reports the settle limit instead of giving up
    /// silently.
    #[test]
    fn unsettled_cascade_reports_the_settle_limit() {
        let (mut c, mut mcu) = rig("cascade", &IDLE);
        let r = c.run_timed(&mut mcu, 1000);
        assert!(matches!(r, Err(RunError::SettleLimit { .. })), "{r:?}");
        assert!(r.unwrap_err().to_string().contains("settle limit"));
    }
}
