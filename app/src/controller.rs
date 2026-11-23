//! Glue between the project and the emulator thread, free of egui so it is unit-testable.
//! Owns the `EmulatorHandle`, remembers which project revision was last sent, and forwards
//! pushbutton presses.
use crate::emulator::{Command, EmulatorHandle};
use crate::project::Project;
use pinboard_core::circuit::component_loader::ComponentLibrary;

pub struct Controller {
    pub emu: EmulatorHandle,
    last_rev: Option<u64>,
    /// Button currently pressed on the emulator side.
    pressed: Option<String>,
    /// Why the project could not be turned into a circuit (UI side); shown in the status bar.
    pub build_error: Option<String>,
}

impl Controller {
    pub fn new() -> Self {
        Self::with_emulator(EmulatorHandle::spawn())
    }

    pub fn with_emulator(emu: EmulatorHandle) -> Self {
        Controller {
            emu,
            last_rev: None,
            pressed: None,
            build_error: None,
        }
    }

    /// Send `SetCircuit` when the project's revision changed since the last call. A project
    /// that does not build sets `build_error` and sends nothing (the old circuit keeps running).
    /// Returns whether a command was sent. One integer compare per frame when nothing changed.
    pub fn sync_circuit(&mut self, project: &Project, lib: &ComponentLibrary) -> bool {
        let rev = project.revision();
        if self.last_rev == Some(rev) {
            return false;
        }
        self.last_rev = Some(rev);
        match project.to_circuit_spec(lib) {
            Ok(spec) => {
                self.build_error = None;
                self.emu.send(Command::SetCircuit {
                    spec: Box::new(spec),
                    extra: project.instance_variants(lib),
                });
                true
            }
            Err(e) => {
                self.build_error = Some(format!("circuit: {e}"));
                false
            }
        }
    }

    /// Forward a change of the held button (`None` = nothing held).
    pub fn sync_buttons(&mut self, pressed: Option<&str>) {
        if self.pressed.as_deref() == pressed {
            return;
        }
        if let Some(old) = self.pressed.take() {
            self.emu.send(Command::SetButton {
                component_id: old,
                pressed: false,
            });
        }
        if let Some(id) = pressed {
            self.emu.send(Command::SetButton {
                component_id: id.to_string(),
                pressed: true,
            });
            self.pressed = Some(id.to_string());
        }
    }

    #[cfg(test)]
    fn held(&self) -> Option<&str> {
        self.pressed.as_deref()
    }
}

impl Default for Controller {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::emulator::Snapshot;
    use crate::project::{PlacedPart, Rotation};
    use crate::quickstart::{blink_hex, place_blink_demo};
    use crate::state::board_toml;
    use pinboard_core::board::Board;
    use pinboard_core::circuit::breadboard::Hole;
    use pinboard_core::circuit::netlist::Node;
    use std::path::PathBuf;
    use std::time::{Duration, Instant};

    fn root() -> PathBuf {
        PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/.."))
    }
    fn lib() -> ComponentLibrary {
        ComponentLibrary::scan(root().join("components")).unwrap()
    }
    fn fresh() -> Project {
        let b = Board::load(board_toml(&root(), "uno")).unwrap();
        Project::default_for("uno", &b)
    }
    fn load_blink(c: &Controller) {
        let hex = std::fs::read_to_string(blink_hex(&root(), "uno")).unwrap();
        c.emu.send(Command::Load {
            board_toml: board_toml(&root(), "uno"),
            hex,
        });
    }
    /// Poll until `pred` holds or 3 s pass.
    fn wait_for(c: &Controller, pred: impl Fn(&Snapshot) -> bool) -> Snapshot {
        let end = Instant::now() + Duration::from_secs(3);
        loop {
            let s = c.emu.snapshot();
            if pred(&s) || Instant::now() > end {
                return s;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    #[test]
    fn blink_demo_lights_the_led_end_to_end() {
        let l = lib();
        let mut p = fresh();
        place_blink_demo(&mut p, &l).unwrap();
        let mut c = Controller::new();
        assert!(c.sync_circuit(&p, &l));
        assert!(c.build_error.is_none());
        load_blink(&c);
        c.emu.send(Command::SetSpeed(0.1));
        c.emu.send(Command::Run);
        let (mut hi, mut lo) = (false, false);
        let end = Instant::now() + Duration::from_secs(5);
        while !(hi && lo) && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(3));
            if let Some(b) = c.emu.snapshot().leds.first().map(|l| l.brightness) {
                hi |= b > 0.5;
                lo |= b < 0.05;
            }
        }
        let s = c.emu.snapshot();
        assert!(s.circuit_error.is_none(), "{:?}", s.circuit_error);
        assert_eq!(s.leds[0].id, "led1");
        assert!(hi && lo, "hi {hi} lo {lo}");
        // Emptying the project removes the LED.
        let empty = fresh();
        assert!(c.sync_circuit(&empty, &l));
        let s = wait_for(&c, |s| s.leds.is_empty());
        assert!(s.leds.is_empty(), "LED did not vanish");
    }

    /// The Blink demo, placed on `board`, must light and darken its LED through the emulator.
    fn demo_on(board: &str) {
        let l = lib();
        let b = Board::load(board_toml(&root(), board)).unwrap();
        let mut p = Project::default_for(board, &b);
        place_blink_demo(&mut p, &l).unwrap();
        let mut c = Controller::new();
        assert!(c.sync_circuit(&p, &l));
        assert!(c.build_error.is_none(), "{board}: {:?}", c.build_error);
        let hex = std::fs::read_to_string(blink_hex(&root(), board)).unwrap();
        c.emu.send(Command::Load {
            board_toml: board_toml(&root(), board),
            hex,
        });
        c.emu.send(Command::SetSpeed(0.1));
        c.emu.send(Command::Run);
        let (mut max, mut min) = (0.0f32, 1.0f32);
        let end = Instant::now() + Duration::from_secs(5);
        while !(max > 0.5 && min < 0.05) && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(3));
            if let Some(b) = c.emu.snapshot().leds.first().map(|l| l.brightness) {
                max = max.max(b);
                min = min.min(b);
            }
        }
        let s = c.emu.snapshot();
        assert!(s.circuit_error.is_none(), "{board}: {:?}", s.circuit_error);
        assert!(max > 0.5 && min < 0.05, "{board}: max {max} min {min}");
    }

    #[test]
    fn blink_demo_runs_on_uno_and_mega() {
        demo_on("uno");
        demo_on("mega2560");
    }

    #[test]
    fn revision_bumps_on_mutations_not_on_idle() {
        use crate::project::History;
        let l = lib();
        let mut p = fresh();
        let mut c = Controller::new();
        assert!(c.sync_circuit(&p, &l), "first sync sends");
        assert!(!c.sync_circuit(&p, &l), "unchanged: nothing sent");
        let mut h = History::default();
        let mut step = |p: &mut Project, f: &mut dyn FnMut(&mut Project)| {
            let before = p.revision();
            f(p);
            assert_ne!(p.revision(), before);
            assert!(c.sync_circuit(p, &l));
            assert!(!c.sync_circuit(p, &l));
        };
        step(&mut p, &mut |p| {
            p.add_part(PlacedPart::new(
                "led1",
                "led",
                Hole::strip('b', 10),
                Rotation::R0,
            ))
        });
        step(&mut p, &mut |p| {
            p.part_mut("led1").unwrap().rotation = Rotation::R90;
        });
        step(&mut p, &mut |p| {
            p.add_wire(Node::BoardPin("D13".into()), Node::BoardPin("GND".into()))
                .unwrap();
        });
        step(&mut p, &mut |p| {
            p.remove_wire(0);
        });
        h.record(&p);
        step(&mut p, &mut |p| {
            p.remove_part("led1");
        });
        step(&mut p, &mut |p| {
            assert!(h.undo(p));
        });
        step(&mut p, &mut |p| {
            assert!(h.redo(p));
        });
        // Replacing the project (load, board switch) never reuses a stamp.
        let old = p.revision();
        p = fresh();
        assert_ne!(p.revision(), old);
        // View-only changes: pan/zoom/hover live in CanvasState, not in the project; reads
        // and failed edits leave the stamp alone.
        let r = p.revision();
        let _ = p.part("nope");
        assert!(!p.remove_part("nope"));
        assert!(p.part_mut("nope").is_none());
        assert!(p.remove_wire(5).is_none());
        assert_eq!(p.revision(), r);
        let mut st = crate::ui::canvas::CanvasState::default();
        st.view.pan(10.0, 5.0);
        st.view.zoom_at(1.5, (3.0, 3.0));
        assert_eq!(p.revision(), r);
    }

    #[test]
    fn button_forwarding_sequence() {
        let l = lib();
        let mut p = fresh();
        p.add_part(PlacedPart::new(
            "btn",
            "pushbutton",
            Hole::strip('e', 10),
            Rotation::R0,
        ));
        let mut c = Controller::new();
        c.sync_circuit(&p, &l);
        load_blink(&c);
        c.sync_buttons(None);
        assert_eq!(c.held(), None);
        c.sync_buttons(Some("btn"));
        assert_eq!(c.held(), Some("btn"));
        c.sync_buttons(Some("btn"));
        c.sync_buttons(None);
        assert_eq!(c.held(), None);
        c.sync_buttons(Some("btn"));
        // Stop releases.
        c.emu.send(Command::Stop);
        c.sync_buttons(None);
        assert_eq!(c.held(), None);
        // Switching directly between two buttons releases the first.
        c.sync_buttons(Some("a"));
        c.sync_buttons(Some("b"));
        assert_eq!(c.held(), Some("b"));
        let s = wait_for(&c, |s| s.loaded);
        assert!(
            s.loaded && s.circuit_error.is_none(),
            "{:?}",
            s.circuit_error
        );
    }

    #[test]
    fn extra_variants_build_and_errors_report() {
        let l = lib();
        let b = Board::load(board_toml(&root(), "uno")).unwrap();
        let mut p = fresh();
        place_blink_demo(&mut p, &l).unwrap();
        p.part_mut("led1").unwrap().color = Some(pinboard_core::circuit::component::LedColor::Blue);
        let extra = p.instance_variants(&l);
        assert!(extra.iter().any(|c| c.name() == "led@blue"));
        assert!(
            l.get("led@blue").is_none(),
            "base library lacks the variant"
        );
        let spec = p.to_circuit_spec(&l).unwrap();
        let c = Controller::new();
        load_blink(&c);
        c.emu.send(Command::SetCircuit {
            spec: Box::new(spec.clone()),
            extra,
        });
        let s = wait_for(&c, |s| !s.leds.is_empty());
        assert!(s.circuit_error.is_none(), "{:?}", s.circuit_error);
        assert_eq!(s.leds.len(), 1);
        // Without the variant the same spec is rejected and reported.
        c.emu.send(Command::SetCircuit {
            spec: Box::new(spec),
            extra: vec![],
        });
        let s = wait_for(&c, |s| s.circuit_error.is_some());
        assert!(s.circuit_error.is_some(), "missing variant not reported");
        assert!(!s.leds.is_empty(), "previous circuit kept");
        // UI-side build errors never reach the emulator.
        let mut bad = fresh();
        bad.add_part(PlacedPart::new(
            "x1",
            "no_such_part",
            Hole::strip('b', 10),
            Rotation::R0,
        ));
        let mut ctl = Controller::new();
        assert!(!ctl.sync_circuit(&bad, &l));
        assert!(ctl.build_error.is_some());
        assert!(!ctl.sync_circuit(&bad, &l), "no retry while unchanged");
        let _ = b;
    }
}
