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
Not yet wired: circuit/breadboard (`Circuit::update`), button presses, LED brightness.

## Snapshots (`emulator::Snapshot`)

Published to `Arc<Mutex<Snapshot>>` after every slice and command (latest wins).
`EmulatorHandle::snapshot()` clones it; fields: `loaded`, `running`, `cycles`, `sim_seconds`,
`pins` (driven/level for all 70 pins), `toggles` (level changes per pin), `leds` (empty until
the circuit is wired), `serial_tx` (`TxByte{usart, byte, cycle}`, handed out exactly once;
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
| centre | `panels::canvas_placeholder` | `ui/panels.rs` | canvas worker |
| left | `panels::palette_placeholder` | `ui/panels.rs` | placement worker |
| bottom | `panels::serial_placeholder` (calls `ui/serial.rs::show`) | `ui/serial.rs` | serial monitor |
| right | `panels::code_placeholder` | `ui/panels.rs` | code panel worker |

To take over a panel: add `ui/<name>.rs`, `pub mod <name>;` in `ui/mod.rs`, change one call in
`app.rs`, delete the placeholder. Extra per-panel state: add a field to `App` (or to `AppState`
if it must be saved; it derives serde with `#[serde(default)]`).

## Tests

`cargo test -p pinboard-app` is headless (emulator thread only, no window): real-time pacing,
D13 toggles, stop/reset, prompt Stop at 50x and 99x, corrupt, empty and whitespace hex, missing
board, serial bytes cleared on load, forced panic, clean drop.

## Licensing

`pinboard-core` stays MIT OR Apache-2.0 and never depends on the app. The app is
GPL-3.0-only (`app/LICENSE`, verbatim from gnu.org) and may depend on core.

Direct dependencies (all GPL-3.0 compatible): `pinboard-core` (MIT OR Apache-2.0), `eframe 0.29`
(MIT OR Apache-2.0), `egui 0.29` (MIT OR Apache-2.0), `serde 1` (MIT OR Apache-2.0).
Transitive tree (160 crates, `cargo tree -e normal -p pinboard-app --prefix none | sort -u`):
MIT, Apache-2.0, Zlib, BSD-2/3, ISC, Unicode-3.0, BSL-1.0, CC0, Unlicense, 0BSD; fonts bundled
by egui `default_fonts` are OFL-1.1 and Ubuntu Font Licence 1.0 (redistributable). Re-run
`cargo metadata` and check licenses whenever a crate is added; avoid GPL-incompatible ones
(for example GPL-2.0-only).
