# Desktop architecture (`engine/` + `desktop/`)

Two Rust crates and a frontend make up the desktop app:

- **Engine crate (`engine/`, `pinboard-engine`, GPL-3.0-only, no GUI deps).** All UI-independent
  logic: `emulator`, `controller`, `project`, `projectfolder`, `placement`, `program`, `settings`,
  `quickstart`, `view` (pure geometry), `toolchain` (arduino-cli, sketches, diagnostics) and `state`
  (modes, prefs, `SerialSettings`, `DrawerTab`, `data_dir`, `BOARDS`, `board_toml`).
- **Tauri backend (`desktop/src-tauri`, `pinboard-desktop`).** Thin command and event glue over the
  engine. Commands and state: `docs/desktop-backend.md`.
- **Frontend (`desktop/ui`, Svelte 5 + TypeScript).** Layout, design tokens and components:
  `docs/desktop-ui.md`.

Run: `cargo run -p pinboard-desktop` (or the Tauri dev script in `desktop/ui`). Data root
(the directory holding `boards/`): `PINBOARD_DATA_DIR`, else the executable's ancestors, else
the repo root.

The egui app (`app/`, crate `pinboard-app`) was removed in Phase 8 (ROADMAP T9). Its UI design notes
are superseded by `docs/desktop-ui.md`; the old source is in git history before the removal commit.

## Threads

- **UI thread** (Tauri command handlers and the webview): reads state, sends commands. Never blocks on the emulator.
- **Emulator thread** (`emulator.rs`): `Mcu` is `!Send` (Rc/RefCell), so it is built inside the
  thread on `Command::Load`. Idle: blocks in `recv_timeout(200 ms)`. Running: ~1 ms loop.
  Each pass adds `owed += wall dt * 16 MHz * speed` (dt capped at 10 ms), then runs the owed
  cycles in chunks of at most 20 000 cycles per `run_cycles` call, stopping when the 2 ms slice
  budget is spent. Commands are handled between slices, so Stop takes effect within one chunk
  plus one slice (measured well under 50 ms at 50x and 99x, debug and release). After the loop
  the backlog is capped at 10 ms of emulated time, so a slow host drops cycles instead of
  catching up in a burst. Speed `>= MAX_SPEED` (100x) runs flat out in the same 2 ms slices,
  in the same 20 000-cycle chunks. Slices and commands are wrapped in `catch_unwind`; a panic
  drops the session and shows `emulator panic: ...` as an error.
- `Load` rejects an empty or whitespace-only hex (`hex file is empty`), clears pending serial
  bytes from the previous session, and names the data root when the board file is missing.
  The caller never sends `Load` when the hex file cannot be read; it reports `hex: <path>: <error>`
  instead.
- Dropping `EmulatorHandle` disconnects the channel; the thread exits and is joined.

## Commands (`emulator::Command`, std mpsc, caller to emulator)

`Load{board_toml, hex}` (paused, from reset), `Run`, `Stop`, `Reset`, `SetSpeed(f32)`,
`SetPin{pin, level}` / `SetAnalog{pin, volts}` (external stimulus), `SerialRx{index, bytes}`.
`SetCircuit{spec: Box<CircuitSpec>, extra: Vec<Component>}` (`extra` = per-instance variants such as
`resistor@330ohm`, inserted into the thread's library clone before building) is built inside the thread (components are scanned from
`<data root>/components`, derived from the board path), may precede `Load`, and is rebuilt on
`Load` and `Reset`. A spec that fails to build (short circuit, unknown part) sets
`Snapshot::circuit_error` and keeps the previous circuit. `SetButton{component_id, pressed}`
presses a pushbutton (remembered across rebuilds); `SetPin` doubles as the generic external pin.

## Circuit in the loop

With a circuit, the run loop uses 2000-cycle chunks (125 us emulated) instead of 20 000.
After each chunk `Circuit::update_mcu` runs; it only solves when the `PinBus` version changed
(or a button toggled), so idle pins cost nothing. `PinEvent`s carry no cycle stamp, so a pin
change is resolved to chunk granularity (<= 125 us). LED brightness in the snapshot is the
cycle-weighted average of the per-chunk brightness over the last slice (~2 ms wall): slow
blinks show full on/off, PWM or kHz toggling shows its duty cycle. Limit: pulses shorter than
a chunk can alias at the chunk edge. Snapshot fields: `leds` (`LedState{id, brightness,
current_ma}`), `circuit_warnings` (overcurrent pins), `floating` (floating net count),
`circuit_error`.

## Snapshots (`emulator::Snapshot`)

Published to `Arc<Mutex<Snapshot>>` after every slice and command (latest wins).
`EmulatorHandle::snapshot()` clones it; fields: `loaded`, `running`, `cycles`, `sim_seconds`,
`pins` (driven/level for all 70 pins), `toggles` (level changes per pin), `leds`, `circuit_warnings`, `floating`, `circuit_error`, `serial_tx` (`TxByte{usart, byte, cycle}`, handed out exactly once;
the backend appends them to its per-USART serial buffer), `usart_count`, `usart_baud` (per USART,
from UBRR/U2X read off the data bus; `None` while RX and TX are off), `error`, `mcycles_per_s`.

## Controller and project state (`controller.rs`, `project.rs`)

`Controller` (no GUI, unit-tested) owns the `EmulatorHandle`. The backend calls `sync_circuit(project, lib)`
after each edit: if `Project::revision()` differs from the last one sent it runs `to_circuit_spec` +
`instance_variants` and sends `SetCircuit`; a build error is reported and nothing is sent. Unchanged: one integer
compare. `revision` is a process-wide stamp (`Rev`, not serialized, ignored by `PartialEq`) taken by every new
project (load, board switch) and bumped by `add_part`, `part_mut`, `remove_part`, `add_wire`, `remove_wire`,
undo/redo and `touch()`. Edit `components`/`wires` directly only together with `touch()`. Pan, zoom and hover
live in the frontend and never touch it. An empty project sends a circuit with no parts.
`sync_buttons(pressed)` sends `SetButton` on change; a released button is cleared whenever the snapshot is not
running (Stop).

- `project.rs` `Project` (serde): board name, `breadboards: Vec<PlacedBreadboard>` (id, preset, origin, rotation; old single-breadboard files migrate to id 0),
  board and breadboard `GridPos` origins (2.54 mm cells), `components: Vec<PlacedPart>` (id, component,
  origin `(breadboard, Hole)`, `Rotation`, optional `resistance_ohm` / LED `color` overrides), `wires`, `hex_path`.
  `default_for(name, &Board)` puts the breadboard 2 cells right of the board; `workspace()` validates with
  core overlap rules. `to_circuit_spec(&ComponentLibrary) -> Result<CircuitSpec, ProjectError>` maps every part to leg
  holes. Overrides become library variants named `resistor@330ohm` / `led@blue`; build the circuit with
  `instance_library(&lib)`. `validate(&lib, &board)` returns warnings (strip shorts, unconnected pins, build errors).
  `add_wire` rejects zero length and duplicates; `History` is a 100-deep snapshot undo/redo of parts, breadboards
  and wires (plus wire colours). `save` / `load` write project JSON (all fields `#[serde(default)]`, old files load).
- `projectfolder.rs`: the `<Name>/<Name>.pinboard` folder format (see `docs/project-format.md`).
- `placement.rs` (unit-tested): pin offsets from the footprint (mm relative to pin 0, rounded to the 2.54 grid,
  rotated clockwise), `leg_holes`, `check(bb_id, ...)` (off-board and occupied are errors, two legs in one strip a
  warning), `occupancy` keyed `(breadboard id, hole)`, `Geom` hit box, `dist_to_segment`. A part's legs always sit on
  the one breadboard of its anchor hole. The pushbutton pins are 3 cells apart (7.62 mm) so it straddles the gap.
- `view.rs` (pure geometry): `View {origin, scale}` px/mm; `to_screen/to_mm`, `zoom_at` (cursor point fixed,
  limits 0.3..300, NaN/inf ignored), `pan`, `fit`, `AutoFit` (5% margin; refits on first frame, board switch,
  project load, Blink demo, Fit and viewport resize unless the user panned or zoomed since the last fit).
  Header pins follow docs/board-format.md (Eagle Y flipped, XIO rule); `board_pins` also lists the pinless ICSP
  header as `ICSP.0..5` (core's names). `resolve_wire_endpoint` returns a header pin first (radius
  `pin_hit_radius_px`: 0.6 pitch, 9..20 px), else the nearest hole of ANY breadboard (`hole_hit_radius_px`:
  8..16 px, holes ignored below 3 px pitch). `pin_description` builds the tooltip text (`D13 / PB5 / SCK / LED_BUILTIN`).
  `node_mm` / `wire_ends_mm` place endpoints; pins that share a name (the three GND) are one electrical node.
  `bb_to_mm` / `mm_to_bb` / `bb_body_contains` map a breadboard's cell frame to the workspace for any origin and
  quarter turn.
- `quickstart.rs`: `examples(data, board)`, `place_blink_demo` (D13 to a10, LED b10/b11, 220 ohm c11..c15, a15 to GND).
- `settings.rs`: `{project_path, hex_path}` in `<config>/pinboard/settings.json` (`PINBOARD_CONFIG_DIR`, else
  APPDATA, `~/Library/Application Support`, XDG/`~/.config`); atomic write; corrupt or missing = defaults; write
  failures are returned to the caller.

## Frontend and placement UI

Canvas, palette, wire tool, breadboard placement and the Program mode are described in `docs/desktop-ui.md`
and `docs/desktop-backend.md`. The engine supplies the rules (placement, overlap, wire endpoints, circuit spec);
the frontend supplies the gestures.

## Tests

`cargo test -p pinboard-engine` is headless (no window): emulator thread (real-time pacing, D13 toggles,
stop/reset, prompt Stop at 50x and 99x, corrupt, empty and whitespace hex, missing board, serial bytes cleared on
load, forced panic, clean drop); `controller.rs` (Blink demo end to end: LED brightness > 0.5 and < 0.05 at 0.1x,
revision bumps, button forwarding, `extra` variants, error reporting); `settings.rs` round trip and corrupt file;
`quickstart.rs` example listing per board; `view.rs` and `placement.rs` geometry. Frontend unit tests:
`cd desktop/ui && npm test` (serial parsing, circuit geometry, project round trip, sim, canvas).

## Licensing

`pinboard-core` stays MIT OR Apache-2.0 and never depends on the engine or the desktop app. The engine and
the desktop app are GPL-3.0-only (`engine/LICENSE` and `desktop/src-tauri/LICENSE`, verbatim from gnu.org) and
may depend on core.

Engine direct dependencies: `pinboard-core` (MIT OR Apache-2.0), `serde 1`, `serde_json 1` (both MIT OR Apache-2.0).
Check licenses of any new crate and avoid GPL-incompatible ones (for example GPL-2.0-only). Re-run
`cargo tree -e normal -p pinboard-engine --prefix none | sort -u` to list the transitive set.
