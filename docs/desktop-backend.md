# Desktop backend (Tauri commands and events)

Code: `desktop/src-tauri/src/{state,project_cmds,sim_cmds}.rs`. All logic is in plain `Backend` methods (tested without a window); `#[tauri::command]` wrappers are thin. TS wrappers: `desktop/ui/src/lib/api.ts`, types: `types.ts` (browser mode returns mocks).

`Backend` (managed state) owns the engine `Controller`/emulator thread, the open `ProjectFolder`, the in-memory schematic and the component library. Recent list: `recent_projects.json` next to the settings file (engine `settings_path()`), falling back to the data dir.

## Project commands
| Command | Args | Returns |
|---|---|---|
| `project_create` | parent, name, description, controller (`uno`/`mega2560`) | `ProjectInfo` |
| `project_open` | path (`.pinboard` or folder) | `ProjectInfo` |
| `project_save` | - | `ProjectInfo` (writes meta incl. speed, and schematic) |
| `project_rename` | newName | `ProjectInfo` |
| `project_recent` / `project_current` | - | paths (existing only) / `ProjectInfo?` |
| `take_startup_error` | - | `string?` (pending OS-open failure, cleared once read) |
| `project_list_sources` | - | relative paths (`.ino/.c/.h/.cpp`) |
| `source_read` / `source_write` | path [, text] | text / - (path confined to the project) |
| `schematic_load` / `schematic_save` | - / schematic JSON | JSON / - (save also pushes to the simulator) |
| `set_program_mode_enabled` | `bool?` (null clears) | `ProjectInfo`, persisted in the `.pinboard` |
| `program_owns_board` | - | bool; stored flag only, unset = false (Arduino IDE path). No serial work. |
| `dialog_pick_folder`, `dialog_pick_project` | - | path or null (tauri-plugin-dialog) |

Errors are strings. `.pinboard` is registered as a file association in `tauri.conf.json`.

## Simulation commands
`sim_load_hex(path, board?)` (board defaults to the open project's controller, else `uno`), `sim_run`, `sim_stop`, `sim_reset`, `sim_set_speed(speed)` (finite, `0.01..=10`, else error), `sim_serial_send(usart, bytes)` (at most 4096 bytes), `sim_apply_schematic(schematic)` (push unsaved edits; returns the circuit build error, if any).

## Events
- `sim-snapshot` (~30 Hz, never faster than 33 ms): `SimSnapshot` = loaded, running, cycles, sim_seconds, speed, `pins[{level, driven, pwm_duty}]` (`pwm_duty` 0..1 or null: duty measured from output edges over ~10 ms windows, needs 4+ edges), `leds[{id, brightness}]`, `board_leds{l (D13), tx, rx (50 ms hold after serial activity), on (program loaded)}`, `serial[{usart, bytes}]` (each byte delivered once), error, circuit_error, mcycles_per_s, `part_outputs{part id: {output name: f64}}` (named outputs such as `rpm`, `sounding`, `brightness_1`; parts with no outputs and non-finite values are omitted; refreshed with every snapshot). `probe_voltages{key: f64|null}`: voltage of each node requested with `sim_probe_set`, `null` = open (floating net, node outside the solved circuit, no circuit); empty without probes.
- `sim_probe_set(probes: [{key, node}])`: replaces the probed nodes (empty list = probing off, zero cost). `node` is core `Node` JSON (`{"BoardPin":"D13"}`, `{"Hole":{"breadboard":0,"hole":{"Strip":{"col":"a","row":5}}}}`, `{"Pin":{"component":"r1","pin":"a"}}`); `key` is the caller's label echoed in `probe_voltages`. At most 16 probes, keys 1..=256 bytes and unique. Engine side: `Command::SetProbes` / `Snapshot::probe_voltages`, read from the last solved state via `Circuit::voltage` (strips share one net, so any hole of a strip reads the strip's voltage).
- `project-opened` (`ProjectInfo`): the OS opened a `.pinboard` (argument at startup, macOS `Opened` event). `project-open-failed` (string) on error. `project_current` and `take_startup_error` let a late-loading UI pull the state (the UI calls both on mount, after registering its listeners). Opening or creating a project stops and resets the simulation.

## Toolchain commands (`toolchain_cmds.rs`)
| Command | Args | Returns |
|---|---|---|
| `toolchain_status` | - | `{cli_found, cli_path, version, core_installed, setup ('cli_missing'/'core_missing'/null), help[], install_cmd}` |
| `program_build` | `upload: bool` | `()`; starts a background compile of `ProjectFolder::sketch_dir` and streams `compile-event`s. Errors (strings) when: no project, programming not enabled (`program_mode_enabled != true`), no `<Name>.ino`, read-only folder, unknown controller, build already running. |

`compile-event` payload: `kind` (`started`/`line`/`finished`), `upload`, `stream`, `text`, `ok`, `error`, `setup`, `diagnostics[{severity,file,line,col,message}]`, `size`, `uploaded`. Upload = compile, then `sim_load_hex` with the project controller and `Run` (`uploaded: true`); a load failure turns `ok` false. FQBN: uno `arduino:avr:uno`, mega2560 `arduino:avr:mega`. The UI saves all files before calling.

## Instruments: oscilloscope (`engine/src/trace.rs`)
- `sim_trace_set(probes: [{key, node}])` (same validation as `sim_probe_set`; empty = off, buffers freed, pin-edge logging off) and `sim_trace_pull(windowS, cols, knownEpoch?, knownT?)` -> `{epoch, t_end, t_start, unchanged, channels:[{key, t:[s], v:[V|null]}]}`. Engine: `Command::SetTrace`, `EmulatorHandle::trace_pull` (reads a shared `TraceStore`, never blocks emulation).
- Samples are `(CPU cycle, volts)` per probe in a ring of 200k, change-only, zero-order hold (a sample holds to the next; `t_end` is the end of recorded time). Time is simulation time since the last reset; `epoch` bumps on Reset/Load so timestamps never run backwards within an epoch. Speed changes do not matter.
- Edge-exact: `PinBus` logs every MCU pin change with the bus clock while logging is on; after each chunk the worker replays the edges on a copy of the pin states and re-solves the circuit at each (max 32 per chunk, beyond that the chunk-end sample applies). Timing is exact to the instruction. Plus a chunk-end sample (125 us).
- Pull decimation (Rust): with at most `2*cols` samples in the window the exact samples are returned; otherwise min and max per column (so a one-sample glitch survives): at most `2*cols + 2` points per channel. `known` = previous `(epoch, t_end)` answers `unchanged` with no points.
- Idle cost: `None` tracer, edge log off: blink at max speed 88.5-89.2 Mcycles/s vs 88.6-89.1 on main (`bench_trace_overhead`, ignored).
- Pin drive visibility: a net touched by nothing but an MCU pin (bare pin, or a wire/strip with no part) reads the pin's unloaded level: 5.000 V / 0 V for an output driven HIGH/LOW, VCC for INPUT_PULLUP (no load, so no drop across the 35 k pull-up), open for a floating input. With any load the usual 25 ohm output resistance applies (D13 -> LED -> 220 ohm: 4.70 V pin, 2.68 V mid). USART TX is routed to the pin bus: while TXEN is set D1 (Uno; Mega USART0..3: D1, D18, D16, D14) is forced to an output, idle high, with start/data (LSB first)/parity/stop edges stamped at their exact cycle, so a scope on TX shows Serial frames (RX pins stay inputs). Known limits: SPI (SCK/MOSI) and TWI (SDA/SCL) are still not driven on the pin bus; timer output-compare pins already are.
- Tests: `engine/src/emulator/trace_tests.rs` (blink period 2.00002 s, PWM 490.20 Hz / 25.1 % and 976.56 Hz / 50.4 %, edge jitter, LED levels, reset epoch, off), `trace.rs` unit tests, `sim_cmds.rs` `trace_round_trip_with_ui_json`.
