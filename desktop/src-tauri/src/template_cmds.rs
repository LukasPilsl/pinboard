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

/// 10k pot on A0: a to GND, wiper to A0, b to 5V, so the knob position 0..1 reads 0..5 V
/// (same as `engine::quickstart::place_pot_demo`).
fn pot_circuit() -> Value {
    json!({
        "preset": "full",
        "parts": [
            {"id": "pot1", "component": "potentiometer", "hole": "b10", "rot": 0, "props": {}},
        ],
        "wires": [
            {"a": {"kind": "board", "pin": "GND"}, "b": {"kind": "hole", "bb": 0, "hole": "a10"}},
            {"a": {"kind": "board", "pin": "A0"}, "b": {"kind": "hole", "bb": 0, "hole": "a11"}},
            {"a": {"kind": "board", "pin": "5V"}, "b": {"kind": "hole", "bb": 0, "hole": "a12"}},
        ],
    })
}

/// The `millis_pwm` sketch analogWrites D9 (Uno, 25 %) and D5 (Mega, 50 %); LED + 220 ohm to GND.
fn pwm_pin(board: &str) -> &'static str {
    if board == "mega2560" {
        "D5"
    } else {
        "D9"
    }
}

fn pwm_circuit(board: &str) -> Value {
    let mut c = blink_circuit();
    c["wires"][0]["a"]["pin"] = json!(pwm_pin(board));
    c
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
            circuit: match id {
                "blink_classic" => Some(blink_circuit()),
                "adc_read" => Some(pot_circuit()),
                "millis_pwm" => Some(pwm_circuit(board)),
                _ => None,
            },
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
        for board in BOARDS {
            let has = |id| b.template_load(id, board).unwrap().circuit.is_some();
            assert!(has("blink_classic") && has("adc_read") && has("millis_pwm"));
            assert!(!has("serial_hello"));
        }
        let pwm = b
            .template_load("millis_pwm", "mega2560")
            .unwrap()
            .circuit
            .unwrap();
        assert_eq!(pwm["wires"][0]["a"]["pin"], "D5");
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

    /// Collect `ms` of serial output text (usart 0) as lines, polling snapshots until `done`.
    fn poll_until(
        b: &Backend,
        timeout: Duration,
        mut f: impl FnMut(&crate::sim_cmds::SimSnapshot) -> bool,
    ) -> bool {
        let start = Instant::now();
        while start.elapsed() < timeout {
            std::thread::sleep(Duration::from_millis(10));
            if let Some(s) = b.poll_snapshot(Instant::now()) {
                assert!(s.circuit_error.is_none(), "{:?}", s.circuit_error);
                if f(&s) {
                    return true;
                }
            }
        }
        false
    }

    fn backend_with(
        id: &str,
        board_name: &str,
        place: impl Fn(
            &mut pinboard_engine::project::Project,
            &pinboard_core::circuit::component_loader::ComponentLibrary,
        ) -> Result<(), String>,
    ) -> (Backend, tempfile::TempDir) {
        use pinboard_core::board::Board;
        use pinboard_engine::project::Project;
        use pinboard_engine::state::board_toml;
        let t = tempfile::tempdir().unwrap();
        let b = Backend::new(
            pinboard_engine::state::data_dir(),
            t.path().join("recent.json"),
        )
        .unwrap();
        let info = b.template_load(id, board_name).unwrap();
        assert!(info.circuit.is_some());
        b.sim_load_hex(&info.hex_path, Some(board_name)).unwrap();
        let board = Board::load(board_toml(&b.data_dir, board_name)).unwrap();
        let mut p = Project::default_for(board_name, &board);
        place(&mut p, &b.lib).unwrap();
        b.sim_apply_schematic(serde_json::to_value(&p).unwrap())
            .unwrap();
        (b, t)
    }

    /// Real backend, no window: adc_read template circuit; moving the pot through
    /// `sim_set_input` changes the value the sketch prints (0.25 -> ~256, 0.75 -> ~767).
    #[test]
    fn adc_read_follows_pot_input() {
        let (b, _t) = backend_with(
            "adc_read",
            "uno",
            pinboard_engine::quickstart::place_pot_demo,
        );
        b.sim_set_input("pot1", 0.25).unwrap();
        b.sim_set_speed(1.0).unwrap();
        b.sim_run();
        let mut text = String::new();
        let last = |t: &str| -> Option<i32> {
            let mut it = t.lines().rev();
            it.next(); // possibly incomplete
            it.next().and_then(|l| l.trim().parse().ok())
        };
        let mut seen_low = false;
        let mut seen_high = false;
        let mut moved = false;
        let ok = poll_until(&b, Duration::from_secs(90), |s| {
            for c in s.serial.iter().filter(|c| c.usart == 0) {
                text.push_str(&String::from_utf8_lossy(&c.bytes));
            }
            match (moved, last(&text)) {
                (false, Some(v)) if text.lines().count() >= 4 => {
                    seen_low = (v - 256).abs() <= 4;
                    if seen_low {
                        b.sim_set_input("pot1", 0.75).unwrap();
                        moved = true;
                        text.clear();
                    }
                    false
                }
                (true, Some(v)) if text.lines().count() >= 4 => {
                    seen_high = (v - 767).abs() <= 4;
                    seen_high
                }
                _ => false,
            }
        });
        b.lock().controller.emu.send(Command::Stop);
        assert!(
            ok && seen_low && seen_high,
            "low {seen_low} high {seen_high}: {text:?}"
        );
    }

    /// Real backend, no window: millis_pwm template circuit; D9 duty is measured near 64/255
    /// (25 %), D5 near 128/255 (50 %), and the LED on D9 shows a partial brightness.
    #[test]
    fn millis_pwm_reports_duty_and_dims_led() {
        let (b, _t) = backend_with("millis_pwm", "uno", |p, lib| {
            pinboard_engine::quickstart::place_led_demo(p, lib, "D9")
        });
        b.sim_set_speed(1.0).unwrap();
        b.sim_run();
        let (mut d9, mut d5, mut led) = (None, None, None);
        let ok = poll_until(&b, Duration::from_secs(90), |s| {
            d9 = s.pins.get(9).and_then(|p| p.pwm_duty);
            d5 = s.pins.get(5).and_then(|p| p.pwm_duty);
            led = s.leds.iter().find(|l| l.id == "led1").map(|l| l.brightness);
            d9.is_some()
                && d5.is_some()
                && led.is_some_and(|b| b > 0.05 && b < 0.4)
                && s.sim_seconds > 0.2
        });
        b.lock().controller.emu.send(Command::Stop);
        assert!(ok, "no duty: D9 {d9:?} D5 {d5:?}");
        assert!((d9.unwrap() - 64.0 / 255.0).abs() < 0.03, "D9 {d9:?}");
        assert!((d5.unwrap() - 128.0 / 255.0).abs() < 0.03, "D5 {d5:?}");
        let l = led.unwrap();
        assert!(l > 0.05 && l < 0.4, "LED brightness {l}");
    }
}
