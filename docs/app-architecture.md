# Desktop app architecture (`app/`, crate `pinboard-app`)

egui/eframe app, GPL-3.0-only. Run: `cargo run -p pinboard-app` (needs a display). Data root
(the directory holding `boards/`): `PINBOARD_DATA_DIR`, else the executable's ancestors, else
the repo root. Quick start: toolbar `Blink demo` (places LED + 220 ohm on D13 if the canvas is empty, loads
blink, runs) or `Examples` (firmware/out/*_<board>.hex). Or type a hex path and press Load.

**Engine crate (`engine/`, `pinboard-engine`, GPL-3.0-only, no GUI deps).** The UI-independent logic lives here so a Tauri backend can reuse it: `emulator`, `controller`, `project`, `placement`, `program`, `settings`, `quickstart`, `view` (pure geometry), `toolchain`, and the plain-data half of `state` (modes, prefs, `SerialSettings`, `DrawerTab`, `data_dir`). `app` re-exports these modules from `main.rs` and keeps `AppState` (it holds egui-side `CanvasState`/`Editor`) plus `ui/*`.

UI shell (Build | Program modes, theme tokens, layout model): see `docs/ui-design.md`. The old right
"Program" panel is gone; program info now sits in the Program-mode side panel.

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

## Integration (`controller.rs`, `app.rs`)

`Controller` (no egui, unit-tested) owns the `EmulatorHandle`. Each frame, after the panels ran,
`App` calls `sync_circuit(project, lib)`: if `Project::revision()` differs from the last one sent it
runs `to_circuit_spec` + `instance_variants` and sends `SetCircuit`; a build error goes to
`AppState::build_error` (status bar), nothing is sent. Unchanged: one integer compare. `revision` is a
process-wide stamp (`Rev`, not serialized, ignored by `PartialEq`) taken by every new project (load, board
switch) and bumped by `add_part`, `part_mut`, `remove_part`, `add_wire`, `remove_wire`, undo/redo and
`touch()`. Edit `components`/`wires` directly only together with `touch()`. Pan, zoom and hover
live in `CanvasState` and never touch it. An empty project sends a circuit with no parts.
`sync_buttons(ed.pressed)` sends `SetButton` on change; `pressed` clears on mouse-up, when the pointer
leaves the canvas, and whenever the snapshot is not running (Stop), which releases the button.
The canvas matches `Snapshot.leds[i].id` to part ids: halo + core scaled by brightness (> 0.02), outline always,
no per-part overcurrent label (warnings name MCU pins, not parts; the status bar shows "overcurrent: D13").
Header pins D0..: dot filled = driven output, ring = input, bright = high, dim = low (zoom >= 14 px pitch; pin index
from `board.pins[].digital`). A pin named in `circuit_warnings` is drawn red and 1.4x larger.
`quickstart.rs`: `examples(data, board)`, `place_blink_demo` (D13 to a10, LED b10/b11, 220 ohm c11..c15, a15 to GND).
`settings.rs`: `{project_path, hex_path}` in `<config>/pinboard/settings.json` (`PINBOARD_CONFIG_DIR`, else
APPDATA, `~/Library/Application Support`, XDG/`~/.config`); atomic write; corrupt or missing = defaults; write
failures show in the status bar. Both paths are auto-loaded on the first frame if the files exist.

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

- `project.rs` `Project` (serde, in `AppState.project`): board name, `breadboards: Vec<PlacedBreadboard>` (id, preset, origin, rotation; old single-breadboard files migrate to id 0),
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
  XIO rule); `board_pins` also lists the pinless ICSP header as `ICSP.0..5` (core's names). Wire endpoints:
  `resolve_wire_endpoint(view, board, project, screen_px)` returns a header pin first (radius
  `pin_hit_radius_px`: 0.6 pitch, 9..20 px), else the nearest hole of ANY breadboard
  (`hole_hit_radius_px`: 8..16 px, holes ignored below 3 px pitch). `pin_description` builds the tooltip text
  (`D13 / PB5 / SCK / LED_BUILTIN`). `node_mm` / `wire_ends_mm` place endpoints; pins that share a name (the
  three GND) are one electrical node, drawn to the physical pin nearest the other end. `bb_to_mm` / `mm_to_bb` /
  `bb_body_contains` map a breadboard's own cell frame to the workspace for any origin and quarter turn.
- `ui/canvas.rs` plus `ui/canvas/`: `canvas.rs` is the frame loop (input, pick order part > wire > breadboard,
  keys, tooltips, `CanvasState` with `hover: Option<Endpoint>`); `board.rs` draws the artwork, header pin
  markers, level dots and names (no art: names from 12 px pitch; with art its silkscreen labels show);
  `breadboards.rs` draws every breadboard (rotation, culling per breadboard, bars below 4 px pitch) and holds the
  placement ghost, move, rotate and delete; `parts.rs` draws parts turned with their breadboard, ghost with
  reason, move across breadboards; `wires.rs` wire tool, drawing, hit test, net label; `tests.rs` headless tests.
- Breadboards are components: palette category "Breadboards" (`BreadboardPreset::all()`), drag onto the canvas or
  click-to-arm then click (ghost centred on the pointer, snapped to the 2.54 grid, red + reason on overlap with the
  board or another breadboard, touching allowed; R turns it before placing). Select tool: pressing a breadboard
  body selects it (parts and wires take priority), dragging moves it (every cell re-validated, the last valid
  pose is kept), R rotates a quarter turn (refused on overlap), Delete removes it with its parts and wires
  (`Project::remove_breadboard`; one undo step restores all), Esc cancels a drag. With the wire tool armed, a
  hole starts a wire instead. Everything records into `History` (which snapshots breadboards, parts, wires and
  wire colours) and bumps `Project::revision`. `Project` gained `check_breadboard`, `set_breadboard_pose`,
  `breadboard_at_mm`, `hole_pos_mm`, `wire_colors` (chosen `WIRE_COLORS` index per wire, keyed by endpoints,
  pruned with the wire).
- `placement.rs` (no egui, unit-tested): pin offsets from the footprint (mm relative to pin 0, rounded to the 2.54 grid,
  rotated clockwise), `leg_holes`, `check(bb_id, ...)` (off-board and occupied are errors, two legs in one strip a
  warning), `occupancy` keyed `(breadboard id, hole)`, `Geom` hit box, `dist_to_segment`. A part's legs always sit on
  the one breadboard of its anchor hole. The pushbutton pins are 3 cells apart (7.62 mm) so it straddles the gap.
- Editing (`ui/palette.rs` `Editor`, not saved): palette entries drag (egui `DragAndDrop` payload) or click-to-arm then
  click; ghost is green/red with a reason tooltip. Select tool: click, drag to move (re-validated), R rotate,
  Delete/Backspace remove, Ctrl/Cmd+Z, +Shift+Z or +Y undo/redo. Wire tool (W or button): click hole/header pin, click
  second; hover shows a ring and a tooltip (pin name/function, net name once connected); Esc cancels; wires are
  selectable and deletable, and take one of 8 jumper colours chosen in the properties. Properties: resistor E12 + ohm
  field, LED color, breadboard info. While running, holding the mouse on a pushbutton sets `Editor::pressed`
  (forwarded by `Controller::sync_buttons`). File menu: Save/Open project take a typed path.
- Not verified visually: no one has run the window yet.

## Tests

`cargo test -p pinboard-app` is headless (emulator thread, project and view geometry; no window): real-time pacing,
D13 toggles, stop/reset, prompt Stop at 50x and 99x, corrupt, empty and whitespace hex, missing
board, serial bytes cleared on load, forced panic, clean drop. `controller.rs` tests: Blink demo end to end (LED
brightness > 0.5 and < 0.05 at 0.1x), revision bumps, button forwarding, `extra` variants and error reporting;
`settings.rs` round trip and corrupt file; `quickstart.rs` example listing per board.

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

## Canvas auto-fit and empty hex path

`view::AutoFit` refits the canvas (5% margin) on first frame, board switch, project load, Blink demo, Fit, and viewport resize, unless the user panned/zoomed since the last fit. `toolbar::read_hex("")` returns `HexError::EmptyPath`, which `load` treats as a no-op with a neutral status hint (never `load_error`). The flash usage bar is a painter-drawn rect bar (no ProgressBar).
