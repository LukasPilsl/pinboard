//! Starter templates: resolves the firmware hex for a board and the starter circuit (in the UI
//! store's model: breadboard preset, parts, wires). The UI places the circuit and calls
//! `sim_load_hex` with `hex_path`.
use crate::state::Backend;
use serde::Serialize;
use serde_json::{json, Value};
use tauri::State;

/// `(id, name)`; hex files are `firmware/out/<id>_<board>.hex`.
pub const TEMPLATES: [(&str, &str); 4] = [
    ("blink_classic", "Blink"),
    ("adc_read", "Analog read"),
    ("millis_pwm", "Millis and PWM"),
    ("serial_hello", "Serial hello"),
];
const BOARDS: [&str; 2] = ["uno", "mega2560"];

#[derive(Debug, Clone, Serialize)]
pub struct TemplateInfo {
    pub id: String,
    pub name: String,
    pub hex_path: String,
    /// Starter circuit, `None` for sketches that need no parts.
    pub circuit: Option<Value>,
}

/// D13 -> LED -> 220 ohm -> GND on a full breadboard (same as `engine::quickstart::place_blink_demo`).
fn blink_circuit() -> Value {
    json!({
        "preset": "full",
        "parts": [
            {"id": "led1", "component": "led", "hole": "b10", "rot": 0, "props": {"color": "red"}},
            {"id": "resistor1", "component": "resistor", "hole": "c11", "rot": 0, "props": {"resistance_ohm": 220.0}},
        ],
        "wires": [
            {"a": {"kind": "board", "pin": "D13"}, "b": {"kind": "hole", "bb": 0, "hole": "a10"}},
            {"a": {"kind": "board", "pin": "GND"}, "b": {"kind": "hole", "bb": 0, "hole": "a15"}},
        ],
    })
}

impl Backend {
    pub fn template_load(&self, id: &str, board: &str) -> Result<TemplateInfo, String> {
        let (tid, name) = TEMPLATES
            .iter()
            .find(|t| t.0 == id)
            .ok_or_else(|| format!("unknown template '{id}'"))?;
        if !BOARDS.contains(&board) {
            return Err(format!("unknown board '{board}'"));
        }
        let hex = self
            .data_dir
            .join("firmware")
            .join("out")
            .join(format!("{tid}_{board}.hex"));
        if !hex.is_file() {
            return Err(format!("missing firmware {}", hex.display()));
        }
        Ok(TemplateInfo {
            id: id.into(),
            name: (*name).into(),
            hex_path: hex.to_string_lossy().into_owned(),
            circuit: (id == "blink_classic").then(blink_circuit),
        })
    }
}

#[tauri::command]
pub fn template_load(b: State<Backend>, id: String, board: String) -> Result<TemplateInfo, String> {
    b.template_load(&id, &board)
}

#[cfg(test)]
mod tests {
    use super::*;
    use pinboard_engine::emulator::Command;
    use std::time::{Duration, Instant};

    #[test]
    fn resolves_all_templates_and_rejects_bad_ids() {
        let t = tempfile::tempdir().unwrap();
        let b = Backend::new(
            pinboard_engine::state::data_dir(),
            t.path().join("recent.json"),
        )
        .unwrap();
        for (id, _) in TEMPLATES {
            for board in BOARDS {
                let i = b.template_load(id, board).unwrap();
                assert!(i.hex_path.ends_with(&format!("{id}_{board}.hex")));
            }
        }
        assert!(b.template_load("nope", "uno").is_err());
        assert!(b.template_load("blink_classic", "../uno").is_err());
    }

    /// Real backend, no window: template hex + blink circuit (as the engine builds it) ->
    /// D13 toggles in snapshots and the LED part's brightness follows it.
    #[test]
    fn blink_template_toggles_d13_and_led_brightness() {
        use pinboard_core::board::Board;
        use pinboard_engine::project::Project;
        use pinboard_engine::state::board_toml;
        let t = tempfile::tempdir().unwrap();
        let b = Backend::new(
            pinboard_engine::state::data_dir(),
            t.path().join("recent.json"),
        )
        .unwrap();
        // The Phase 1 raw-timing hex is not a template any more; load it directly.
        let hex = b.data_dir.join("firmware/out/blink_uno.hex");
        b.sim_load_hex(hex.to_str().unwrap(), Some("uno")).unwrap();
        let board = Board::load(board_toml(&b.data_dir, "uno")).unwrap();
        let mut p = Project::default_for("uno", &board);
        pinboard_engine::quickstart::place_blink_demo(&mut p, &b.lib).unwrap();
        b.sim_apply_schematic(serde_json::to_value(&p).unwrap())
            .unwrap();
        // 0.01x: the firmware's 1 ms half period lasts 100 ms of wall time, visible per snapshot.
        b.sim_set_speed(0.01).unwrap();
        b.sim_run();
        let (mut hi, mut lo, mut bright, mut dark) = (false, false, false, false);
        let start = Instant::now();
        let mut now = start;
        while !(hi && lo && bright && dark) && start.elapsed() < Duration::from_secs(10) {
            std::thread::sleep(Duration::from_millis(10));
            now += Duration::from_millis(40);
            if let Some(s) = b.poll_snapshot(now) {
                if let Some(p) = s.pins.get(13) {
                    hi |= p.level;
                    lo |= !p.level;
                }
                if let Some(l) = s.leds.iter().find(|l| l.id == "led1") {
                    bright |= l.brightness > 0.5;
                    dark |= l.brightness < 0.05;
                }
                assert!(s.circuit_error.is_none(), "{:?}", s.circuit_error);
            }
        }
        b.lock().controller.emu.send(Command::Stop);
        assert!(hi && lo, "D13 did not toggle (hi {hi}, lo {lo})");
        assert!(
            bright && dark,
            "LED brightness did not change ({bright} {dark})"
        );
    }

    /// The Blink template at 1x: `template_load` hex + circuit, real emulator time. The classic
    /// sketch holds D13 high for 1 s and low for 1 s, so the LED must be seen lit and dark within
    /// 2.5 simulated seconds. Bounded by simulated time: a debug build emulates well below 16 MHz.
    /// The 220 ohm red LED of the circuit tops out near 0.61, so "lit" is > 0.5.
    #[test]
    fn blink_classic_template_blinks_visibly_at_1x() {
        use pinboard_core::board::Board;
        use pinboard_engine::project::Project;
        use pinboard_engine::state::board_toml;
        let t = tempfile::tempdir().unwrap();
        let b = Backend::new(
            pinboard_engine::state::data_dir(),
            t.path().join("recent.json"),
        )
        .unwrap();
        let info = b.template_load("blink_classic", "uno").unwrap();
        assert!(info.hex_path.ends_with("blink_classic_uno.hex"));
        assert!(info.circuit.is_some());
        b.sim_load_hex(&info.hex_path, Some("uno")).unwrap();
        let board = Board::load(board_toml(&b.data_dir, "uno")).unwrap();
        let mut p = Project::default_for("uno", &board);
        pinboard_engine::quickstart::place_blink_demo(&mut p, &b.lib).unwrap();
        b.sim_apply_schematic(serde_json::to_value(&p).unwrap())
            .unwrap();
        b.sim_set_speed(1.0).unwrap();
        b.sim_run();
        // A state counts once it has lasted 0.5 simulated seconds without interruption; a
        // 1 ms toggle averages to a middle brightness and never qualifies.
        let (mut lit, mut dark) = (false, false);
        let (mut lit_from, mut dark_from): (Option<f64>, Option<f64>) = (None, None);
        let mut sim_s = 0.0;
        let start = Instant::now();
        while !(lit && dark) && sim_s < 2.5 && start.elapsed() < Duration::from_secs(60) {
            std::thread::sleep(Duration::from_millis(10));
            if let Some(s) = b.poll_snapshot(Instant::now()) {
                sim_s = s.sim_seconds;
                if let Some(l) = s.leds.iter().find(|l| l.id == "led1") {
                    lit_from = if l.brightness > 0.5 {
                        lit_from.or(Some(sim_s))
                    } else {
                        None
                    };
                    dark_from = if l.brightness < 0.05 {
                        dark_from.or(Some(sim_s))
                    } else {
                        None
                    };
                    lit |= lit_from.is_some_and(|t| sim_s - t >= 0.5);
                    dark |= dark_from.is_some_and(|t| sim_s - t >= 0.5);
                }
                assert!(s.circuit_error.is_none(), "{:?}", s.circuit_error);
            }
        }
        b.lock()
            .controller
            .emu
            .send(pinboard_engine::emulator::Command::Stop);
        assert!(
            lit && dark,
            "LED did not blink visibly at 1x (lit {lit}, dark {dark}, sim {sim_s:.2} s)"
        );
    }
}
