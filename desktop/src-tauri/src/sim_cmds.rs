//! Simulation bridge: emulator commands and the throttled `sim-snapshot` event.
use crate::state::{Backend, ACTIVITY_HOLD, SNAPSHOT_INTERVAL, SPEED_MAX, SPEED_MIN};
use pinboard_core::circuit::Node;
use pinboard_engine::emulator::Command;
use pinboard_engine::state::board_toml;
use pinboard_engine::trace::TracePull;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;
use std::time::Instant;
use tauri::{AppHandle, Emitter, Manager, State};

/// Largest single `sim_serial_send` payload.
pub const SERIAL_SEND_MAX: usize = 4096;
/// Most probed nodes at once (the multimeter uses 2; the oscilloscope will add a few).
pub const PROBES_MAX: usize = 16;
/// Longest probe key.
pub const PROBE_KEY_MAX: usize = 256;

/// One probed node: the UI's own `key` (echoed in `probe_voltages`) and the core `Node` JSON
/// (`{"BoardPin":"D13"}`, `{"Hole":{"breadboard":0,"hole":{"Strip":{"col":"a","row":5}}}}`,
/// `{"Pin":{"component":"r1","pin":"a"}}`).
#[derive(Debug, Clone, Deserialize)]
pub struct ProbeReq {
    pub key: String,
    pub node: Node,
}

/// Board ids are `^[a-z0-9_-]+$`: they name a directory under the data dir.
fn valid_board_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_' || c == b'-')
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct PinDto {
    pub level: bool,
    /// `Some` when the MCU drives the pin, `None` when it is an input.
    pub driven: Option<bool>,
    /// Duty cycle 0..=1 while the MCU drives the pin with a repeating waveform (PWM).
    pub pwm_duty: Option<f32>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct LedDto {
    pub id: String,
    pub brightness: f32,
}

#[derive(Debug, Clone, Serialize, PartialEq, Default)]
pub struct BoardLeds {
    /// Pin 13 level.
    pub l: bool,
    pub tx: bool,
    pub rx: bool,
    /// Powered: a program is loaded.
    pub on: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct SerialChunk {
    pub usart: usize,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SimSnapshot {
    pub loaded: bool,
    pub running: bool,
    pub cycles: u64,
    pub sim_seconds: f64,
    pub speed: f64,
    pub pins: Vec<PinDto>,
    pub leds: Vec<LedDto>,
    pub board_leds: BoardLeds,
    pub serial: Vec<SerialChunk>,
    pub error: Option<String>,
    pub circuit_error: Option<String>,
    pub mcycles_per_s: f64,
    /// Per-part named outputs (`speed`, `rpm`, `sounding`, `brightness_1`, ...) by part id.
    /// Parts without outputs are omitted; non-finite values are dropped (JSON has no NaN).
    pub part_outputs: BTreeMap<String, BTreeMap<String, f64>>,
    /// Voltage of each node requested with `sim_probe_set`, by the caller's key; `null` = open
    /// (floating net, node outside the solved circuit, no circuit). Empty without probes.
    pub probe_voltages: BTreeMap<String, Option<f64>>,
}

/// Engine part outputs -> snapshot field: drops non-finite values and parts left empty.
pub fn part_outputs_dto(
    src: &BTreeMap<String, BTreeMap<String, f64>>,
) -> BTreeMap<String, BTreeMap<String, f64>> {
    src.iter()
        .filter_map(|(id, o)| {
            let o: BTreeMap<String, f64> = o
                .iter()
                .filter(|(_, v)| v.is_finite())
                .map(|(k, v)| (k.clone(), *v))
                .collect();
            (!o.is_empty()).then(|| (id.clone(), o))
        })
        .collect()
}

/// Most probed nodes the scope may trace is `PROBES_MAX`; longest window a pull may ask for.
pub const TRACE_WINDOW_MAX_S: f64 = 120.0;
/// Most display columns a pull may ask for (the engine clamps to the same bound).
pub const TRACE_COLS_MAX: usize = pinboard_engine::trace::MAX_COLS;

/// At most `PROBES_MAX` probes, keys non-empty, at most `PROBE_KEY_MAX` bytes, unique.
fn validate_probes(probes: Vec<ProbeReq>) -> Result<Vec<(String, Node)>, String> {
    if probes.len() > PROBES_MAX {
        return Err(format!(
            "too many probes: {} (max {PROBES_MAX})",
            probes.len()
        ));
    }
    let mut seen = std::collections::BTreeSet::new();
    for p in &probes {
        if p.key.is_empty() || p.key.len() > PROBE_KEY_MAX {
            return Err("probe key must be 1..=256 bytes".into());
        }
        if !seen.insert(p.key.as_str()) {
            return Err(format!("duplicate probe key '{}'", p.key));
        }
    }
    Ok(probes.into_iter().map(|p| (p.key, p.node)).collect())
}

impl Backend {
    /// Validates the multiplier (`0.01..=10`, finite) and forwards it.
    pub fn sim_set_speed(&self, speed: f64) -> Result<f64, String> {
        if !speed.is_finite() || !(SPEED_MIN..=SPEED_MAX).contains(&speed) {
            return Err(format!("speed must be within {SPEED_MIN}..={SPEED_MAX}"));
        }
        let mut g = self.lock();
        g.speed = speed;
        g.controller.emu.send(Command::SetSpeed(speed as f32));
        if let Some(f) = g.folder.as_mut() {
            f.meta.simulation.speed = speed;
        }
        Ok(speed)
    }

    /// Loads a `.hex` file for the open project's controller (or `board`, default `uno`).
    pub fn sim_load_hex(&self, path: &str, board: Option<&str>) -> Result<(), String> {
        let hex = std::fs::read_to_string(Path::new(path)).map_err(|e| format!("{path}: {e}"))?;
        let g = self.lock();
        let board = board
            .map(str::to_string)
            .or_else(|| g.folder.as_ref().map(|f| f.meta.controller.clone()))
            .unwrap_or_else(|| "uno".into());
        // The name becomes a path component under the data dir: allow only safe ids.
        if !valid_board_id(&board) {
            return Err(format!("invalid board id '{board}'"));
        }
        let toml = board_toml(&self.data_dir, &board);
        if !toml.is_file() {
            return Err(format!("unknown board {board}"));
        }
        g.controller.emu.send(Command::Load {
            board_toml: toml,
            hex,
        });
        g.controller.emu.send(Command::SetSpeed(g.speed as f32));
        Ok(())
    }

    /// Set a named input of a circuit part (`pressed`, `position`, ...); see `PartModel::inputs`.
    pub fn sim_set_part_input(&self, part_id: &str, input: &str, value: f64) -> Result<(), String> {
        if !value.is_finite() {
            return Err("input value must be finite".into());
        }
        self.lock().controller.emu.send(Command::SetInput {
            component_id: part_id.to_string(),
            input: input.to_string(),
            value,
        });
        Ok(())
    }

    /// Legacy single-value input: a pushbutton is pressed when `value >= 0.5`; a potentiometer
    /// wiper moves to `value` (0..=1, clamped). The part kind is not known here, so both inputs
    /// are sent and the one the part does not have is ignored.
    pub fn sim_set_input(&self, part_id: &str, value: f64) -> Result<(), String> {
        self.sim_set_part_input(part_id, "pressed", f64::from(u8::from(value >= 0.5)))?;
        self.sim_set_part_input(part_id, "position", value.clamp(0.0, 1.0))
    }

    /// Replaces the probed nodes (empty list = probing off). Validated: at most `PROBES_MAX`
    /// probes, keys non-empty, at most `PROBE_KEY_MAX` bytes, unique.
    pub fn sim_probe_set(&self, probes: Vec<ProbeReq>) -> Result<(), String> {
        let probes = validate_probes(probes)?;
        self.lock().controller.emu.send(Command::SetProbes(probes));
        Ok(())
    }

    /// Oscilloscope: start recording these nodes over simulation time (same validation as
    /// `sim_probe_set`; empty list = off, frees the buffers).
    pub fn sim_trace_set(&self, probes: Vec<ProbeReq>) -> Result<(), String> {
        let probes = validate_probes(probes)?;
        self.lock().controller.emu.send(Command::SetTrace(probes));
        Ok(())
    }

    /// The last `window_s` seconds of simulation time of the traced nodes as at most
    /// `2 * cols + 2` points each (min/max decimated). `known_epoch` + `known_t` from the previous
    /// pull make an unchanged trace answer with a tiny `unchanged: true` reply.
    pub fn sim_trace_pull(
        &self,
        window_s: f64,
        cols: usize,
        known_epoch: Option<u64>,
        known_t: Option<f64>,
    ) -> Result<TracePull, String> {
        if !window_s.is_finite() || window_s <= 0.0 || window_s > TRACE_WINDOW_MAX_S {
            return Err(format!("window must be within 0..={TRACE_WINDOW_MAX_S} s"));
        }
        if cols == 0 || cols > TRACE_COLS_MAX {
            return Err(format!("cols must be within 1..={TRACE_COLS_MAX}"));
        }
        let known = known_epoch.zip(known_t);
        Ok(self.lock().controller.emu.trace_pull(window_s, cols, known))
    }

    pub fn sim_run(&self) {
        self.lock().controller.emu.send(Command::Run);
    }
    /// Freeze the simulation, keeping time and pin/LED state; `sim_run` resumes exactly here.
    pub fn sim_pause(&self) {
        self.lock().controller.emu.send(Command::Stop);
    }
    /// Stop: freeze and reset to the start (time 0, CPU and peripherals reset, program kept).
    pub fn sim_stop(&self) {
        let g = self.lock();
        g.controller.emu.send(Command::Stop);
        g.controller.emu.send(Command::Reset);
    }
    pub fn sim_reset(&self) {
        self.lock().controller.emu.send(Command::Reset);
    }

    /// Sends bytes to a USART receiver and lights the RX board LED briefly.
    pub fn sim_serial_send(
        &self,
        usart: usize,
        bytes: Vec<u8>,
        now: Instant,
    ) -> Result<(), String> {
        if bytes.len() > SERIAL_SEND_MAX {
            return Err(format!(
                "serial send too long: {} bytes (max {SERIAL_SEND_MAX})",
                bytes.len()
            ));
        }
        let mut g = self.lock();
        g.rx_until = Some(now + ACTIVITY_HOLD);
        g.controller.emu.send(Command::SerialRx {
            index: usart,
            bytes,
        });
        Ok(())
    }

    /// Returns a snapshot at most every `SNAPSHOT_INTERVAL`; `None` between ticks. Serial bytes
    /// are consumed only when a snapshot is returned, so none are lost.
    pub fn poll_snapshot(&self, now: Instant) -> Option<SimSnapshot> {
        let mut g = self.lock();
        if g.last_emit
            .is_some_and(|t| now.duration_since(t) < SNAPSHOT_INTERVAL)
        {
            return None;
        }
        g.last_emit = Some(now);
        let s = g.controller.emu.snapshot();
        if !s.serial_tx.is_empty() {
            g.tx_until = Some(now + ACTIVITY_HOLD);
        }
        let mut serial: Vec<SerialChunk> = Vec::new();
        for b in &s.serial_tx {
            match serial.iter_mut().find(|c| c.usart == b.usart) {
                Some(c) => c.bytes.push(b.byte),
                None => serial.push(SerialChunk {
                    usart: b.usart,
                    bytes: vec![b.byte],
                }),
            }
        }
        if let Some(tx) = &g.port_tx {
            for c in serial.iter().filter(|c| c.usart == 0) {
                let _ = tx.send(c.bytes.clone());
            }
        }
        let active = |u: Option<Instant>| u.is_some_and(|t| now < t);
        let pins: Vec<PinDto> = s
            .pins
            .iter()
            .enumerate()
            .map(|(i, p)| PinDto {
                level: p.level,
                driven: p.driven,
                pwm_duty: s.pwm_duty.get(i).copied().flatten(),
            })
            .collect();
        let board_leds = BoardLeds {
            l: pins.get(13).is_some_and(|p| p.level),
            tx: active(g.tx_until),
            rx: active(g.rx_until),
            on: s.loaded,
        };
        Some(SimSnapshot {
            loaded: s.loaded,
            running: s.running,
            cycles: s.cycles,
            sim_seconds: s.sim_seconds,
            speed: g.speed,
            pins,
            leds: s
                .leds
                .iter()
                .map(|l| LedDto {
                    id: l.id.clone(),
                    brightness: l.brightness,
                })
                .collect(),
            board_leds,
            serial,
            error: s.error,
            circuit_error: s.circuit_error.or_else(|| g.controller.build_error.clone()),
            mcycles_per_s: s.mcycles_per_s,
            part_outputs: part_outputs_dto(&s.part_outputs),
            probe_voltages: s
                .probe_voltages
                .iter()
                .map(|(k, v)| (k.clone(), v.filter(|x| x.is_finite())))
                .collect(),
        })
    }
}

/// Background pump: emits `sim-snapshot` at ~30 Hz.
pub fn start_snapshot_pump(app: AppHandle) {
    std::thread::Builder::new()
        .name("sim-snapshot".into())
        .spawn(move || loop {
            std::thread::sleep(SNAPSHOT_INTERVAL);
            let b = app.state::<Backend>();
            if let Some(s) = b.poll_snapshot(Instant::now()) {
                if app.emit("sim-snapshot", s).is_err() {
                    break;
                }
            }
        })
        .expect("spawn snapshot pump");
}

#[tauri::command]
pub fn sim_load_hex(b: State<Backend>, path: String, board: Option<String>) -> Result<(), String> {
    b.sim_load_hex(&path, board.as_deref())
}
/// Sets an external input of a placed part (pushbutton: 1 = pressed, 0 = released).
#[tauri::command]
pub fn sim_set_input(b: State<Backend>, part_id: String, value: f64) -> Result<(), String> {
    b.sim_set_input(&part_id, value)
}

#[tauri::command]
pub fn sim_set_part_input(
    b: State<Backend>,
    part_id: String,
    input: String,
    value: f64,
) -> Result<(), String> {
    b.sim_set_part_input(&part_id, &input, value)
}
/// Sets the nodes whose voltage `sim-snapshot.probe_voltages` reports (the multimeter).
#[tauri::command]
pub fn sim_probe_set(b: State<Backend>, probes: Vec<ProbeReq>) -> Result<(), String> {
    b.sim_probe_set(probes)
}
/// Starts recording the voltage of these nodes over simulation time (the oscilloscope); an empty
/// list stops it.
#[tauri::command]
pub fn sim_trace_set(b: State<Backend>, probes: Vec<ProbeReq>) -> Result<(), String> {
    b.sim_trace_set(probes)
}
/// Pulls the oscilloscope window (see `Backend::sim_trace_pull`).
#[tauri::command]
pub fn sim_trace_pull(
    b: State<Backend>,
    window_s: f64,
    cols: usize,
    known_epoch: Option<u64>,
    known_t: Option<f64>,
) -> Result<TracePull, String> {
    b.sim_trace_pull(window_s, cols, known_epoch, known_t)
}
#[tauri::command]
pub fn sim_run(b: State<Backend>) {
    b.sim_run()
}
#[tauri::command]
pub fn sim_pause(b: State<Backend>) {
    b.sim_pause()
}
#[tauri::command]
pub fn sim_stop(b: State<Backend>) {
    b.sim_stop()
}
#[tauri::command]
pub fn sim_reset(b: State<Backend>) {
    b.sim_reset()
}
#[tauri::command]
pub fn sim_set_speed(b: State<Backend>, speed: f64) -> Result<f64, String> {
    b.sim_set_speed(speed)
}
#[tauri::command]
pub fn sim_serial_send(b: State<Backend>, usart: usize, bytes: Vec<u8>) -> Result<(), String> {
    b.sim_serial_send(usart, bytes, Instant::now())
}
/// Pushes unsaved schematic edits to the simulator (no disk write).
#[tauri::command]
pub fn sim_apply_schematic(b: State<Backend>, schematic: serde_json::Value) -> Result<(), String> {
    b.sim_apply_schematic(schematic)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn backend(tmp: &Path) -> Backend {
        let data = pinboard_engine::state::data_dir();
        Backend::new(data, tmp.join("recent.json")).unwrap()
    }

    #[test]
    fn speed_validation() {
        let t = tempfile::tempdir().unwrap();
        let b = backend(t.path());
        for bad in [0.0, 0.009, 10.01, f64::NAN, f64::INFINITY, -1.0] {
            assert!(b.sim_set_speed(bad).is_err(), "{bad}");
        }
        for ok in [0.01, 1.0, 10.0] {
            assert_eq!(b.sim_set_speed(ok), Ok(ok));
        }
    }

    #[test]
    fn snapshots_are_throttled() {
        let t = tempfile::tempdir().unwrap();
        let b = backend(t.path());
        let t0 = Instant::now();
        assert!(b.poll_snapshot(t0).is_some());
        assert!(b.poll_snapshot(t0 + Duration::from_millis(10)).is_none());
        assert!(b.poll_snapshot(t0 + Duration::from_millis(40)).is_some());
    }

    #[test]
    fn blink_toggles_d13() {
        let t = tempfile::tempdir().unwrap();
        let b = backend(t.path());
        let hex = b.data_dir.join("firmware/out/blink_uno.hex");
        b.sim_load_hex(hex.to_str().unwrap(), Some("uno")).unwrap();
        b.sim_set_speed(10.0).unwrap();
        b.sim_run();
        let start = Instant::now();
        let (mut hi, mut lo) = (false, false);
        let mut now = start;
        while !(hi && lo) && start.elapsed() < Duration::from_secs(8) {
            std::thread::sleep(Duration::from_millis(5));
            now += Duration::from_millis(40);
            if let Some(s) = b.poll_snapshot(now) {
                if let Some(p) = s.pins.get(13) {
                    hi |= p.level;
                    lo |= !p.level;
                }
            }
        }
        assert!(hi && lo, "D13 did not toggle (hi {hi}, lo {lo})");
        b.sim_stop();
    }

    #[test]
    fn pause_keeps_state_stop_resets() {
        let t = tempfile::tempdir().unwrap();
        let b = backend(t.path());
        let hex = b.data_dir.join("firmware/out/blink_uno.hex");
        b.sim_load_hex(hex.to_str().unwrap(), Some("uno")).unwrap();
        b.sim_set_speed(10.0).unwrap();
        let cycles = |b: &Backend| b.lock().controller.emu.snapshot().cycles;
        b.sim_run();
        let start = Instant::now();
        while cycles(&b) < 200_000 && start.elapsed() < Duration::from_secs(8) {
            std::thread::sleep(Duration::from_millis(5));
        }
        b.sim_pause();
        std::thread::sleep(Duration::from_millis(100));
        let (c1, pins1) = {
            let s = b.lock().controller.emu.snapshot();
            (s.cycles, s.pins.clone())
        };
        assert!(c1 > 0);
        std::thread::sleep(Duration::from_millis(100));
        let s2 = b.lock().controller.emu.snapshot();
        assert!(!s2.running);
        assert_eq!(c1, s2.cycles, "pause must freeze time");
        assert_eq!(pins1.len(), s2.pins.len());
        assert!(pins1.iter().zip(&s2.pins).all(|(a, b)| a.level == b.level));
        b.sim_run();
        let start = Instant::now();
        while cycles(&b) <= c1 && start.elapsed() < Duration::from_secs(8) {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(
            cycles(&b) > c1,
            "resume continues from the paused cycle count"
        );
        b.sim_stop();
        std::thread::sleep(Duration::from_millis(100));
        let s3 = b.lock().controller.emu.snapshot();
        assert!(!s3.running);
        assert_eq!(s3.cycles, 0);
        assert!(s3.pins.iter().all(|p| !p.level));
        assert!(s3.leds.iter().all(|l| l.brightness == 0.0));
        // Run at 1x: the 10x speed above would make a fixed-length sleep cover millions of cycles
        // on a fast machine. The reset is what matters: right after resume the clock is near zero.
        b.sim_set_speed(1.0).unwrap();
        b.sim_run();
        assert!(
            cycles(&b) < c1 / 2,
            "stop must reset time to 0 (cycles {} vs paused {c1})",
            cycles(&b)
        );
        b.sim_stop();
    }

    #[test]
    fn part_outputs_dto_drops_empty_and_non_finite() {
        let mut src = BTreeMap::new();
        src.insert(
            "m1".to_string(),
            BTreeMap::from([("rpm".to_string(), 120.0), ("bad".to_string(), f64::NAN)]),
        );
        src.insert(
            "x".to_string(),
            BTreeMap::from([("bad".to_string(), f64::INFINITY)]),
        );
        src.insert("empty".to_string(), BTreeMap::new());
        let d = part_outputs_dto(&src);
        assert_eq!(d.len(), 1);
        assert_eq!(d["m1"], BTreeMap::from([("rpm".to_string(), 120.0)]));
    }

    /// A circuit with an LED yields `part_outputs` in the serialized snapshot.
    #[test]
    fn snapshot_serializes_part_outputs_for_led() {
        use pinboard_core::board::Board;
        use pinboard_engine::project::Project;
        let t = tempfile::tempdir().unwrap();
        let b = backend(t.path());
        let hex = b.data_dir.join("firmware/out/blink_uno.hex");
        b.sim_load_hex(hex.to_str().unwrap(), Some("uno")).unwrap();
        let board = Board::load(board_toml(&b.data_dir, "uno")).unwrap();
        let mut p = Project::default_for("uno", &board);
        pinboard_engine::quickstart::place_blink_demo(&mut p, &b.lib).unwrap();
        b.sim_apply_schematic(serde_json::to_value(&p).unwrap())
            .unwrap();
        b.sim_set_speed(0.01).unwrap();
        b.sim_run();
        let start = Instant::now();
        let mut now = start;
        let mut json = None;
        while json.is_none() && start.elapsed() < Duration::from_secs(10) {
            std::thread::sleep(Duration::from_millis(10));
            now += Duration::from_millis(40);
            if let Some(s) = b.poll_snapshot(now) {
                if s.part_outputs.contains_key("led1") {
                    json = Some(serde_json::to_value(&s).unwrap());
                }
            }
        }
        b.sim_stop();
        let json = json.expect("no snapshot carried part_outputs for led1");
        assert!(json["part_outputs"]["led1"]["brightness"].is_number());
    }

    /// The whole engine path with the exact JSON the UI sends: schematic -> `sim_probe_set` ->
    /// `probe_voltages` in the serialized snapshot, on the Blink circuit while D13 blinks.
    #[test]
    fn probe_voltages_follow_the_blink_circuit() {
        use pinboard_core::board::Board;
        use pinboard_engine::project::Project;
        let t = tempfile::tempdir().unwrap();
        let b = backend(t.path());
        let hex = b.data_dir.join("firmware/out/blink_uno.hex");
        b.sim_load_hex(hex.to_str().unwrap(), Some("uno")).unwrap();
        let board = Board::load(board_toml(&b.data_dir, "uno")).unwrap();
        let mut p = Project::default_for("uno", &board);
        pinboard_engine::quickstart::place_blink_demo(&mut p, &b.lib).unwrap();
        b.sim_apply_schematic(serde_json::to_value(&p).unwrap())
            .unwrap();
        let hole = |h: serde_json::Value| serde_json::json!({"Hole": {"breadboard": 0, "hole": h}});
        let strip = |c: &str, r: u32| serde_json::json!({"Strip": {"col": c, "row": r}});
        let req: Vec<ProbeReq> = serde_json::from_value(serde_json::json!([
            {"key": "d13", "node": {"BoardPin": "D13"}},
            {"key": "a10", "node": hole(strip("a", 10))},
            {"key": "e10", "node": hole(strip("e", 10))},
            {"key": "a11", "node": hole(strip("a", 11))},
            {"key": "a15", "node": hole(strip("a", 15))},
            {"key": "gnd", "node": {"BoardPin": "GND"}},
            {"key": "bare", "node": hole(strip("a", 50))},
        ]))
        .unwrap();
        b.sim_probe_set(req).unwrap();
        b.sim_set_speed(10.0).unwrap();
        b.sim_run();
        let start = Instant::now();
        let mut now = start;
        let (mut hi, mut lo) = (None, None);
        while (hi.is_none() || lo.is_none()) && start.elapsed() < Duration::from_secs(10) {
            std::thread::sleep(Duration::from_millis(10));
            now += Duration::from_millis(40);
            if let Some(s) = b.poll_snapshot(now) {
                let v = serde_json::to_value(&s).unwrap()["probe_voltages"].clone();
                if v["d13"].as_f64().is_some_and(|x| x > 4.0) {
                    hi = Some(v);
                } else if v["d13"].as_f64().is_some_and(|x| x < 0.5) {
                    lo = Some(v);
                }
            }
        }
        b.sim_stop();
        let (hi, lo) = (hi.expect("D13 never high"), lo.expect("D13 never low"));
        let f = |v: &serde_json::Value, k: &str| v[k].as_f64().unwrap();
        // High: the pin net and the whole strip carry ~5 V; GND strip is 0; the LED sits ~2 V
        // below the 220 ohm resistor's far end.
        assert!((f(&hi, "a10") - f(&hi, "d13")).abs() < 1e-9);
        assert_eq!(hi["a10"], hi["e10"], "one strip, one voltage");
        assert!(f(&hi, "a10") > 4.5 && f(&hi, "a10") < 5.1, "{hi}");
        assert!(f(&hi, "a15").abs() < 1e-3 && f(&hi, "gnd").abs() < 1e-3);
        let across_r = f(&hi, "a10") - f(&hi, "a11");
        assert!(
            across_r > 1.0 && across_r < 4.0,
            "resistor drop {across_r} V"
        );
        // Low: everything collapses to ~0 V; a strip nothing touches reads open.
        assert!(f(&lo, "a10").abs() < 0.5, "{lo}");
        assert!(hi["bare"].is_null() && lo["bare"].is_null());
        // Clearing the list removes the field content again.
        b.sim_probe_set(vec![]).unwrap();
        std::thread::sleep(Duration::from_millis(50));
        now += Duration::from_millis(40);
        let s = b.poll_snapshot(now).unwrap();
        assert!(s.probe_voltages.is_empty());
    }
    /// A battery standing on the ground (UI JSON: `ground` instead of `origin`, wires from its
    /// terminals) powers an LED through 330 ohm on the breadboard: (9 - 2.0) V over ~331.5 ohm is
    /// about 21 mA, so the LED is lit; the battery reports 9 V minus its 1.5 ohm drop.
    #[test]
    fn ground_battery_lights_a_breadboard_led_through_the_real_engine() {
        let t = tempfile::tempdir().unwrap();
        let b = backend(t.path());
        let hex = b.data_dir.join("firmware/out/blink_uno.hex");
        b.sim_load_hex(hex.to_str().unwrap(), Some("uno")).unwrap();
        let strip = |c: &str, r: u32| serde_json::json!({"Strip": {"col": c, "row": r}});
        let hole =
            |c: &str, r: u32| serde_json::json!({"Hole": {"breadboard": 0, "hole": strip(c, r)}});
        let pin = |p: &str, n: &str| serde_json::json!({"Pin": {"component": p, "pin": n}});
        let wires = serde_json::json!([
            {"a": pin("battery-9v1", "plus"), "b": hole("a", 10)},
            {"a": pin("battery-9v1", "minus"), "b": hole("a", 15)},
        ]);
        let schematic = serde_json::json!({
            "board": "uno",
            "breadboards": [{"id": 0, "preset": "Full", "origin_cell": {"x": 30, "y": 0}, "rotation": 0}],
            "board_origin": {"x": 0, "y": 0},
            "components": [
                {"id": "battery-9v1", "component": "battery-9v", "ground": {"x_mm": -25.4, "y_mm": 76.2},
                 "rotation": "R0", "resistance_ohm": null, "color": null},
                {"id": "resistor1", "component": "resistor", "origin": [0, strip("b", 10)],
                 "rotation": "R0", "resistance_ohm": 330.0, "color": null},
                {"id": "led1", "component": "led", "origin": [0, strip("c", 14)],
                 "rotation": "R0", "resistance_ohm": null, "color": null},
            ],
            "wires": wires,
            "wire_colors": [],
            "hex_path": "",
        });
        b.sim_apply_schematic(schematic).unwrap();
        // resistor1 spans b10..b14 (400 mil); led1 sits c14 (anode) and c15 (cathode); minus wire on a15.
        b.sim_set_speed(10.0).unwrap();
        b.sim_run();
        let start = Instant::now();
        let mut now = start;
        let mut out = None;
        while out.is_none() && start.elapsed() < Duration::from_secs(10) {
            std::thread::sleep(Duration::from_millis(10));
            now += Duration::from_millis(40);
            if let Some(s) = b.poll_snapshot(now) {
                if s.part_outputs.contains_key("battery-9v1") {
                    out = Some(serde_json::to_value(&s).unwrap());
                }
            }
        }
        b.sim_stop();
        let out = out.expect("no snapshot carried the ground battery");
        let vol = out["part_outputs"]["battery-9v1"]["volts"]
            .as_f64()
            .unwrap();
        assert!(
            vol.is_finite() && vol > 5.0 && vol <= 9.0,
            "battery volts {vol}"
        );
        let led = out["part_outputs"]["led1"]["brightness"].as_f64().unwrap();
        assert!(led > 0.3, "LED brightness {led}");
    }

    /// The whole oscilloscope path with the exact JSON the UI sends: `sim_trace_set` -> run ->
    /// `sim_trace_pull` -> JSON reply. blink_uno toggles D13 every 1 ms (500 Hz) in sim time.
    #[test]
    fn trace_round_trip_with_ui_json() {
        use pinboard_core::board::Board;
        use pinboard_engine::project::Project;
        let t = tempfile::tempdir().unwrap();
        let b = backend(t.path());
        let hex = b.data_dir.join("firmware/out/blink_uno.hex");
        b.sim_load_hex(hex.to_str().unwrap(), Some("uno")).unwrap();
        let board = Board::load(board_toml(&b.data_dir, "uno")).unwrap();
        let mut p = Project::default_for("uno", &board);
        pinboard_engine::quickstart::place_blink_demo(&mut p, &b.lib).unwrap();
        b.sim_apply_schematic(serde_json::to_value(&p).unwrap())
            .unwrap();
        let hole = serde_json::json!({"Hole": {"breadboard": 0, "hole": {"Strip": {"col": "a", "row": 10}}}});
        let req: Vec<ProbeReq> = serde_json::from_value(serde_json::json!([
            {"key": "ch1", "node": {"BoardPin": "D13"}},
            {"key": "ch2", "node": hole},
        ]))
        .unwrap();
        b.sim_trace_set(req).unwrap();
        b.sim_set_speed(10.0).unwrap();
        b.sim_run();
        std::thread::sleep(Duration::from_millis(400));
        b.sim_pause();
        std::thread::sleep(Duration::from_millis(50));
        let pull = b.sim_trace_pull(0.2, 340, None, None).unwrap();
        let j = serde_json::to_value(&pull).unwrap();
        assert!(j["epoch"].is_u64() && j["t_end"].is_f64() && j["unchanged"] == false);
        let ch = &j["channels"][0];
        assert_eq!(ch["key"], "ch1");
        let (t, v) = (ch["t"].as_array().unwrap(), ch["v"].as_array().unwrap());
        assert_eq!(t.len(), v.len());
        assert!(t.len() <= 2 * 340 + 2, "{} points", t.len());
        assert_eq!(j["channels"][1]["key"], "ch2");
        assert_eq!(
            j["channels"][1]["v"], ch["v"],
            "one strip, one voltage: a10 is the D13 net"
        );
        // Period from the rising edges of the pulled points.
        let pts: Vec<(f64, f64)> = t
            .iter()
            .zip(v)
            .filter_map(|(t, v)| Some((t.as_f64()?, v.as_f64()?)))
            .collect();
        let rises: Vec<f64> = pts
            .windows(2)
            .filter(|w| w[0].1 < 2.5 && w[1].1 > 2.5)
            .map(|w| w[1].0)
            .collect();
        assert!(rises.len() > 20, "{} rising edges", rises.len());
        let period = (rises.last().unwrap() - rises[0]) / (rises.len() - 1) as f64;
        assert!((period - 0.002).abs() < 0.00002, "period {period} s");
        // Unchanged since the last pull: a tiny reply, no points.
        let again = b
            .sim_trace_pull(0.2, 340, Some(pull.epoch), Some(pull.t_end))
            .unwrap();
        assert!(again.unchanged && again.channels.is_empty());
        // Bad arguments, duplicate keys, and off.
        assert!(b.sim_trace_pull(0.0, 340, None, None).is_err());
        assert!(b.sim_trace_pull(f64::NAN, 340, None, None).is_err());
        assert!(b.sim_trace_pull(1.0, 0, None, None).is_err());
        assert!(b
            .sim_trace_pull(1.0, TRACE_COLS_MAX + 1, None, None)
            .is_err());
        let dup: Vec<ProbeReq> = serde_json::from_value(serde_json::json!([
            {"key": "a", "node": {"BoardPin": "D13"}},
            {"key": "a", "node": {"BoardPin": "D12"}},
        ]))
        .unwrap();
        assert!(b.sim_trace_set(dup).is_err());
        b.sim_trace_set(vec![]).unwrap();
        std::thread::sleep(Duration::from_millis(100));
        assert!(b
            .sim_trace_pull(1.0, 10, None, None)
            .unwrap()
            .channels
            .is_empty());
    }

    #[test]
    fn probe_set_validates_its_input() {
        let t = tempfile::tempdir().unwrap();
        let b = backend(t.path());
        let n = || Node::BoardPin("5V".into());
        let p = |k: &str| ProbeReq {
            key: k.into(),
            node: n(),
        };
        assert!(b.sim_probe_set(vec![p("a"), p("a")]).is_err());
        assert!(b.sim_probe_set(vec![p("")]).is_err());
        assert!(b
            .sim_probe_set(vec![p(&"x".repeat(PROBE_KEY_MAX + 1))])
            .is_err());
        let many: Vec<ProbeReq> = (0..=PROBES_MAX).map(|i| p(&i.to_string())).collect();
        assert!(b.sim_probe_set(many).is_err());
        assert!(b.sim_probe_set(vec![p("a"), p("b")]).is_ok());
        assert!(b.sim_probe_set(vec![]).is_ok());
    }

    #[test]
    fn board_id_and_serial_limits() {
        for bad in ["", "../uno", "Uno", "uno/x", "uno.toml", "a b"] {
            assert!(!valid_board_id(bad), "{bad}");
        }
        for ok in ["uno", "mega2560", "my_board-2"] {
            assert!(valid_board_id(ok), "{ok}");
        }
        let t = tempfile::tempdir().unwrap();
        let b = backend(t.path());
        let hex = b.data_dir.join("firmware/out/blink_uno.hex");
        let r = b.sim_load_hex(hex.to_str().unwrap(), Some("../uno"));
        assert!(r.unwrap_err().contains("invalid board id"));
        let now = Instant::now();
        assert!(b.sim_serial_send(0, vec![0; SERIAL_SEND_MAX], now).is_ok());
        assert!(b
            .sim_serial_send(0, vec![0; SERIAL_SEND_MAX + 1], now)
            .is_err());
    }

    #[test]
    fn missing_hex_errors() {
        let t = tempfile::tempdir().unwrap();
        let b = backend(t.path());
        assert!(b.sim_load_hex("/nonexistent.hex", None).is_err());
    }
}
