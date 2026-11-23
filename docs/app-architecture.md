# Desktop app architecture (`app/`, crate `pinboard-app`)

egui/eframe app, GPL-3.0-only. Run: `cargo run -p pinboard-app` (needs a display). Data root
(the directory holding `boards/`): `PINBOARD_DATA_DIR`, else the executable's ancestors, else
the repo root. Type a hex path (e.g. `firmware/out/blink_uno.hex`) in the toolbar and press Load.

## Threads

- **UI thread** (eframe): reads state, draws, sends commands. Never blocks on the emulator.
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
  The UI never sends `Load` when the hex file cannot be read; it shows `hex: <path>: <error>`
  in the status bar instead (`AppState::load_error`), and clears it on the next successful load.
- Dropping `EmulatorHandle` disconnects the channel; the thread exits and is joined.

## Commands (`emulator::Command`, std mpsc, UI to emulator)

`Load{board_toml, hex}` (paused, from reset), `Run`, `Stop`, `Reset`, `SetSpeed(f32)`,
`SetPin{pin, level}` / `SetAnalog{pin, volts}` (external stimulus), `SerialRx{index, bytes}`.
`SetCircuit(Box<CircuitSpec>)` is built inside the thread (components are scanned from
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
Not yet wired: circuit/breadboard (spec is ready via `Project::to_circuit_spec`) (`Circuit::update`), button presses, LED brightness.

## Snapshots (`emulator::Snapshot`)

Published to `Arc<Mutex<Snapshot>>` after every slice and command (latest wins).
`EmulatorHandle::snapshot()` clones it; fields: `loaded`, `running`, `cycles`, `sim_seconds`,
`pins` (driven/level for all 70 pins), `toggles` (level changes per pin), `leds`, `circuit_warnings`, `floating`, `circuit_error` (see below), `serial_tx` (`TxByte{usart, byte, cycle}`, handed out exactly once;
`App` appends them to `ui::serial::SerialLog`, which keeps the last 200 000 bytes per USART),
`usart_count`, `usart_baud` (per USART, from UBRR/U2X read off the data bus; `None` while
RX and TX are off), `error`, `mcycles_per_s`.

## Panels and extension points

`ui/mod.rs` defines `UiCtx { state, emu, snap, data_dir, serial_log }`. Each panel is one
`fn(&mut egui::Ui, &mut UiCtx)`. Layout is in `app.rs::update`:

| Area | Function | File | Owner |
|------|----------|------|-------|
| top | `toolbar::show` | `ui/toolbar.rs` | foundation |
| bottom bar | `status::show` | `ui/status.rs` | foundation |
| centre | `canvas::show` | `ui/canvas.rs` | canvas (done) |
| left | `panels::palette_placeholder` (calls `ui/palette.rs::show`) | `ui/palette.rs` | placement (done) |
| bottom | `panels::serial_placeholder` (calls `ui/serial.rs::show`) | `ui/serial.rs` | serial monitor |
| right | `panels::code_placeholder` | `ui/panels.rs` | code panel worker |

To take over a panel: add `ui/<name>.rs`, `pub mod <name>;` in `ui/mod.rs`, change one call in
`app.rs`, delete the placeholder. Extra per-panel state: add a field to `App` (or to `AppState`
if it must be saved; it derives serde with `#[serde(default)]`).

## Canvas, project, view

- `project.rs` `Project` (serde, in `AppState.project`): board name, `BreadboardKind` (Full/Half/FullSplit),
  board and breadboard `GridPos` origins (2.54 mm cells), `components: Vec<PlacedPart>` (id, component,
  origin `(breadboard, Hole)`, `Rotation`, optional `resistance_ohm` / LED `color` overrides), `wires`, `hex_path`.
  `default_for(name, &Board)` puts the breadboard 2 cells right of the board; `workspace()` validates with
  core overlap rules. `to_circuit_spec(&ComponentLibrary) -> Result<CircuitSpec, ProjectError>` maps every part to leg
  holes. Overrides become library variants named `resistor@330ohm` / `led@blue`; build the circuit with
  `instance_library(&lib)`. `validate(&lib, &board)` returns warnings (strip shorts, unconnected pins, build errors).
  `add_wire` rejects zero length and duplicates; `History` is a 100-deep snapshot undo/redo of parts and wires.
  `save` / `load` write project JSON (all fields `#[serde(default)]`, old files load).
- `view.rs` (no egui): `View {origin, scale}` px/mm; `to_screen/to_mm`, `zoom_at` (cursor point fixed,
  limits 0.3..300, NaN/inf ignored), `pan`, `fit`. Header pins follow docs/board-format.md (Eagle Y flipped,
  XIO rule); `nearest_header_pin`, `nearest_hole` (inverse of `Breadboard::hole_cell`), `hole_label`,
  `node_mm` (wire endpoints). Screen points are `(f32, f32)` relative to the canvas top-left.
- `ui/canvas.rs`: draws board silhouette, headers (labels at >= 26 px pitch), breadboard (holes in one
  mesh, culled; bars below 4 px pitch; row numbers and letters at >= 14 px), wires, hover ring + tooltip.
  Input: scroll zoom, right/middle drag or space+drag pan, Fit button. `CanvasState` (not saved) holds the
  view, the loaded `Board` and `hover_hole`/`hover_pin`. `pin_screen_pos` is for the wire tool.
- `placement.rs` (no egui, unit-tested): pin offsets from the footprint (mm relative to pin 0, rounded to the 2.54 grid,
  rotated clockwise), `leg_holes`, `check` (off-board and occupied are errors, two legs in one strip a warning),
  `occupancy`, `Geom` hit box, `dist_to_segment`. The pushbutton pins are 3 cells apart (7.62 mm) so it straddles the gap.
- Editing (`ui/palette.rs` `Editor`, not saved): palette entries drag (egui `DragAndDrop` payload) or click-to-arm then
  click; ghost is green/red. Select tool: click, drag to move (re-validated), R rotate, Delete/Backspace remove,
  Ctrl/Cmd+Z, +Shift+Z or +Y undo/redo. Wire tool (W or button): click hole/header pin, click second; Esc cancels;
  wires are selectable and deletable. Properties: resistor E12 + ohm field, LED color. While running, holding the mouse
  on a pushbutton sets `Editor::pressed` (the emulator wiring must forward it to `Circuit::set_pressed`).
  File menu: Save/Open project take a typed path (no native dialog dependency).
- Not verified visually: no one has run the window yet.

## Tests

`cargo test -p pinboard-app` is headless (emulator thread, project and view geometry; no window): real-time pacing,
D13 toggles, stop/reset, prompt Stop at 50x and 99x, corrupt, empty and whitespace hex, missing
board, serial bytes cleared on load, forced panic, clean drop.

## Licensing

`pinboard-core` stays MIT OR Apache-2.0 and never depends on the app. The app is
GPL-3.0-only (`app/LICENSE`, verbatim from gnu.org) and may depend on core.

Direct dependencies (all GPL-3.0 compatible): `pinboard-core` (MIT OR Apache-2.0), `eframe 0.29`
(MIT OR Apache-2.0), `egui 0.29` (MIT OR Apache-2.0), `serde 1`, `serde_json 1` (both MIT OR Apache-2.0; serde_json was dev-only before).
Transitive tree (160 crates, `cargo tree -e normal -p pinboard-app --prefix none | sort -u`):
MIT, Apache-2.0, Zlib, BSD-2/3, ISC, Unicode-3.0, BSL-1.0, CC0, Unlicense, 0BSD; fonts bundled
by egui `default_fonts` are OFL-1.1 and Ubuntu Font Licence 1.0 (redistributable). Re-run
`cargo metadata` and check licenses whenever a crate is added; avoid GPL-incompatible ones
(for example GPL-2.0-only).
