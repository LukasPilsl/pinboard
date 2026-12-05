# Desktop UI (Tauri 2)

Layout:

- `desktop/src-tauri`: Rust crate `pinboard-desktop` (GPL-3.0), thin Tauri command glue. Commands `list_boards`, `ping` (mock) and `get_board(id)` (board.toml parsed + art.json, embedded with include_str! from `boards/`) until the `engine` crate lands. Window: title Pinboard, 1280x800, min 960x600.
- `desktop/ui`: Vite + Svelte 5 + TypeScript, plain CSS.
  - `src/styles/tokens.css`: design tokens, light/dark via `:root[data-theme]` CSS variables; `base.css`: reset and opacity-only fades. See "Visual system" below.
  - `src/lib/api.ts`: backend calls; falls back to mocks when no Tauri runtime is present (plain browser mode).
  - `src/lib/components/*`: small components (StartScreen, BoardCard, Shell, TopBar, AppMenu, SpeedSlider, ModeSwitch, ComponentsPanel, Canvas, StatusBar, IconButton, ThemeToggle, Logo: mark for the menu button, horizontal lockup for the start screen; art in `assets/logo/`). Add new features as new files here.
  - Fonts: Inter bundled via `@fontsource-variable/inter` (OFL). Icons: `@lucide/svelte` (ISC). Playwright is Apache-2.0, Tauri MIT/Apache-2.0.

Run (from `desktop/ui`, first `npm install`; Node >=20.19/22.12/24 recommended, npm warns EBADENGINE on 23.x but works):

- `npm run tauri dev`: desktop app with hot reload (starts Vite on port 1420). `npm run tauri build` makes the bundle. `scripts/tauri.mjs` runs the CLI from `desktop/src-tauri`; `desktop/package.json` is the Tauri app dir whose `dev`/`build` scripts forward to `ui/`. Aliases: `npm run tauri:dev`, `npm run tauri:build`.
- `npm run build`: type check and production build into `dist/`.
- `npm run shots`: builds, serves the UI in plain browser mode, and writes PNG screenshots (start, shell, menu; light and dark) to `desktop/ui/shots/` (gitignored). One-time: `npx playwright install chromium`. Use these screenshots as the visual feedback loop.

Rust: `cargo build -p pinboard-desktop`, `cargo clippy -p pinboard-desktop -- -D warnings`.

## Board canvas (`src/lib/components/canvas/`)

- `Canvas.svelte`: SVG pan/zoom. World units are mm; the viewBox is derived from the view (`viewport.ts`: `toScreen`, `toWorld`, `zoomAt`, `fitRect`, `gridPitch`), so vector art and text are re-rasterised, never CSS-scaled. Wheel/pinch zooms toward the cursor, drag pans, `pinboard:fit` window event (top bar Fit) refits. Exports via `bind:this`: `fit()`, `pinAt(wx, wy)`, `getPins()`, `screenToWorld()`, `zoomBy()`.
- `pins.ts`: `boardPins(data)` gives every header pin in world mm (y down, same frame as art.json; board.toml y is flipped with `height_mm - y`), `pinAt(pins, wx, wy, radius)` hit-test, tooltip text (e.g. `D13`, `PB7 / SCK / LED_BUILTIN`). ICSP pins are not listed in board.toml and have no hit target; Mega has 86 listed header pins.
- `BoardArt.svelte` + `artStyle.ts`: unified single-render style: per-board PCB gradient with edge bevel and soft shadow; shared part radii (`R_BODY`, `R_SMD`) and gradients per part class (`bodyFill`: header/DC jack plastic, IC with top light and pin-1 dot, uniform SMD rects, metal); sockets with gold-gradient pins; one silkscreen colour/opacity/stroke (`SILK`); labels snap to two sizes (`labelSize`); lit LEDs get a two-layer bloom. Styling only; `boards/*/art.json` is untouched. Pin-name labels are dropped (tooltip instead); only section/identity labels remain, hidden below 4.5 px, nudged away from mounting holes. `Led.svelte`: on-board L/TX/RX/ON, `lit` prop (`leds` map by name).
- Browser mode: `getBoard` in `api.ts` imports `boards/*/board.toml|art.json` via the `@boards` vite alias (one source) and parses TOML with smol-toml (BSD-3).
- Tests: `npm test` (vitest, viewport and pin hit-testing). `npm run shots` also writes `shots/board-<uno|mega2560>-<light|dark>-{fit,z2,z3,z9}.png`.

## Breadboards and parts (`src/lib/circuit/`, `src-tauri/src/circuit_cmds.rs`)

- Commands (all geometry from `core`/`engine`): `breadboard_presets`, `breadboard_layout(preset)` (holes with cell position and net key; presets `full`, `half`, `full_split`, `mini`), `component_library()` (all of `components/*/component.toml`, incl. `jumper`, which the panel hides), `placement_check(req)` (legs, occupied/off-board error, "LED legs share a strip" warning plus strip hole ids) and `circuit_check(spec)` (shared-strip errors naming the part, then `Circuit::build` errors). Hole ids: strip `b3`, rail `T+0`/`B-49`.
- Browser mode: `circuit/mock.ts` reads `layouts.json` (generated from core; `UPDATE_FIXTURES=1 cargo test -p pinboard-desktop fixture` regenerates, the test fails when stale) and `components/*/component.toml` via the `@components` alias. Mock checks reuse `geometry.ts`.
- `geometry.ts`: pure, vitest-tested port of engine placement (rotation, leg holes, overlap rules, nearest hole, part geometry, resistor colour code). World frame is mm, y down; board at the origin, breadboards at `origin cell * 2.54`.
- `store.svelte.ts` (`CircuitStore`): breadboards, parts, selection, armed tool, toasts, snapshot undo/redo (TS stack; engine history is not exposed), `check()`. Wired to the top bar Undo/Redo/Check.
- Canvas: click a panel item to arm it (ghost snaps to holes, green ok / amber warning / red invalid; R rotates the ghost; Esc or right click stops) or drag it onto the canvas. Select/move parts and breadboards by dragging, R rotate, Del delete, Ctrl/Cmd+D duplicate, Ctrl/Cmd+Z / Shift+Z undo/redo. Parts must sit on holes; breadboards may not overlap the board or each other.
- For wires: `Canvas` exports `pinAt` (board pins), `holeAt(wx, wy)` -> `{bb, hole, x, y}` and `partPinAt(wx, wy)` -> `{part, name, hole, x, y}`; `store.holeMm(bb, hole)` and `store.geom(part).pins` give world coordinates.
- Part art is one module per part in `src/lib/parts/<id>.svelte`, auto-registered by `parts/registry.ts` (`import.meta.glob`); `PartArt.svelte` is only the wrapper (transform, leg dots, hot pin, ghost tint) and `Fallback.svelte` draws parts without a module. A module exports its art plus optional `part` metadata (`icon`, `inputs`, `halo`, `body`), see `parts/types.ts`. Pointer interaction (drag-angle, drag-linear, press, toggle, step) is one generic engine (`canvas/gestures.ts`, used by `Canvas.svelte`) driven by the `inputs` descriptors, and every input goes through `sim.setInput` -> `sim_set_part_input`. How to add a part: docs/component-catalog.md section 1.2. Templates (`Templates >` flyout) are a stub list in `api.ts` (`TEMPLATES`, from `firmware/`).
- Tooltips: analog pins read `A0` / `PC0 / ADC0`; the Uno `SDA`/`SCL` headers read `= A4 / PC4 / ...` (alias of the I2C pin). The ICSP and JP headers are not listed in board.toml and have no hit target or tooltip.
- Tests: `npm test` (geometry, snapping, tooltips); `npm run shots` writes `shots/parts-*.png` (panel, templates, ghost, placed, rotated, short circuit, two breadboards).

Free-standing parts: `mount` (component.toml, `ComponentDef.mount`) decides where a part goes. `free` and `any` parts stand on the canvas ground (`Part.ground` = pin 0 in world mm, `bb` -1): pin 0 snaps to the 2.54 mm grid (`snapGround`), the body centres on the cursor, and `store.groundBlockers()` (board, breadboards, other free parts; touching is fine) refuses overlaps with "No room here." Rotation turns about the body centre (`groundRotationTarget`). `store.dragPart` moves any part: breadboard-only parts snap into holes as before, `free` parts only move on the ground, `any` parts plug in when every leg fits a hole and detach to the ground otherwise. Pins of ground parts are ordinary wire/probe targets (`partPinAt`), drawn with a ring. Fit includes ground parts.

## Wires (Dupont jumpers)

- Model: `Wire { id, a, b, color, via[], mid }` in `desktop/ui/src/lib/circuit/types.ts`. Ends (`WireEnd`) are a board header pin (`pin` name for the netlist plus a unique `slot` `header#index`, since names such as GND repeat), a breadboard hole (`bb`, `hole`) or a part pin. Ending on another wire's end plugs into the pin/hole that end sits on (same net, survives deleting the other wire).
- Routing (`wires.ts`, unit-tested incl. a no-diagonal property test): only horizontal/vertical segments. No waypoints: straight if aligned, else a Z whose middle segment is dragged with the bend handle (`mid`). With waypoints (double-click a segment adds one, double-click a waypoint removes it) the path is orthogonalised between them.
- Snapping: nearest of board pin / hole / part pin within max(1.8 mm, 14 px); the target is ringed and named in a tooltip. Click-click or drag creates; clicking empty canvas while drawing adds a waypoint; Esc/right-click cancels; Del deletes; undo/redo via the store; wires follow moved breadboards/parts and are removed with them.
- Art (styling only, hole coordinates untouched): `BreadboardArt.svelte` draws a cream body with bevel, a recessed centre trench, small grey letters/numbers (numbers every 5 above and below the strips), red/blue rail lines in groups of five, and holes as dark rounded squares with a contact glint. `WireArt.svelte` draws the Dupont end as a 0.64 mm square silver pin (darker tip exactly at the hole/pin centre) entering a ridged black boot; the cable starts at the boot end. `BoardArt.svelte` hides the DC jack's solder pads via `visiblePads` in `artStyle.ts` (tested; `art.json` unchanged). Shots: `tests/art.spec.ts` -> `shots/art-*.png`.
- Colour: defaults by net hint (5V/3V3/VIN and `+` rails red, GND and `-` rails black, else a palette); a swatch picker sits on the selected wire. Colour names match the engine's `WIRE_COLORS` order.
- Backend: `circuit_check` takes `wires` as core `Wire` JSON (`{"BoardPin":..}`, `{"Hole":..}`, `{"Pin":..}`). `store.project()` builds the engine `Project` JSON; Shell pushes it with `sim_apply_schematic` 250 ms after any change.
- Tests: `tests/wires.spec.ts` drags a wire from every header pin of Uno and Mega to a breadboard hole with real pointer events and asserts each in the store.

## Program mode (`src/lib/program/`)

Wired into `Shell.svelte` with one `{#if mode === 'program'}` branch. `ProgramMode.svelte` is the view (Arduino IDE 2 look-alike, no Sketchbook/Boards Manager): toolbar (Verify check, Upload arrow, board select showing the project controller, "Programming: On/Off" switch), slim rail, file tabs (`.ino/.c/.h/.cpp`, new-file `+`, unsaved dot, Cmd/Ctrl+S -> `source_write`), bottom drawer (Output, Problems, Serial Monitor, Serial Plotter), status bar.
- Enable flow (`enableState.ts`, tested): `program_mode_enabled` null -> greyed view + dialog (Enable / Keep disabled = back to Build, stores `false`); true -> live; false -> greyed (content kept) + Enable banner. The switch persists through `set_program_mode_enabled`.
- Editor: Monaco (`monaco-editor`, MIT) bundled locally with the Vite editor worker (`monaco.ts`, no CDN), loaded lazily. Plotter: uPlot (MIT). Serial parsing (`serial.ts`) implements the plotter rules (`label:value`, comma/space/tab, non-finite = gap); the egui version it was ported from was removed in Phase 8.
- Build: `buildStore.svelte.ts` saves all files, calls `program_build(upload)` and folds `compile-event`s into Output/Problems (click -> editor line). Missing arduino-cli/core shows the setup help with Re-check.
- Browser mode: in-memory 3-file project, mock build refusal; `window.__pinboardMock = {program_mode_enabled}` presets the state, `window.__pbSerial(text)` / `__pbConnect(bool)` feed serial for screenshots (`tests/program.spec.ts` -> `shots/program-*.png`).

## Project flows (`desktop/ui/src/lib/project/`)

- Start screen: a board card starts an unsaved scratch project ("Untitled", Build mode, no folder). Recents combine `project_recent` (paths that exist) with UI metadata in localStorage (`pinboard.recents`: controller, last opened); paths the backend dropped show greyed with "Folder not found" and a remove button. "Open project" uses `dialog_pick_project`.
- `session.svelte.ts` is the singleton for the open project: `info` (null = scratch), dirty state (`docState.ts`: compares the circuit JSON with the last saved one), dialogs and every action (open, recent, save, save as, rename, leave guard).
- Menu and shortcuts: New project (= back to the start screen to pick a controller), Open, Open recent, Save, Save as (copies sources), Rename, Back to start. Cmd/Ctrl+N/O/S. Save on a scratch project opens the Save dialog (name rules from `validate.ts`, location via `dialog_pick_folder`, preview `<Location>/<Name>/<Name>.pinboard`); it calls `project_create` then `schematic_save`. Leaving with unsaved changes asks Save / Don't save / Cancel.
- Autosave: none; the schematic is written on Save only. Title: `<Name> — Pinboard`, prefixed with a dot when dirty. Program mode in the desktop app needs a saved project (a scratch project is sent to the Save dialog first).
- Opening loads `schematic_load` via `fromProject.ts` (inverse of `toProject`; wire waypoints and board pin slots are not stored by the engine format and are re-derived).
- Browser mode: `api.ts` has an in-memory fake file system; Playwright hooks `window.__pbFs` (`remove(path)`, `pickFolder`, `pickProject`). Scenarios: `tests/project.spec.ts`.

## Live simulation (`src/lib/sim/`)

- `sim.svelte.ts` (`sim`, started by Shell) subscribes to `sim-snapshot`: run state, sim time, eased LED brightness per part id (rAF, ~70 ms), board LEDs (L = D13, TX, RX; ON = USB power, always lit), pin levels for tooltips (`pinmap.ts`: Uno A0..A5 = 14..19, Mega A0..A15 = 54..69; shows HIGH/LOW and output/input, no PWM duty in snapshots yet).
- Top bar: Run (disabled with a hint until a program is loaded), Stop, Reset, log speed slider 0.01x..10x (`sim_set_speed`). Status bar: Running/Stopped, program name, `t = .. s at ..x`.
- Pushbutton parts are momentary while the simulation runs (pointer down/up -> `sim_set_input(part_id, 1|0)` -> engine `SetButton`). Potentiometer: dragging the knob (body centre, horizontal/vertical drag) or the slider bar shown under the canvas while a pot is selected calls `sim.setKnob` -> `sim_set_input(part_id, 0..1)` -> engine `SetPosition`; a tooltip shows volts and percent. Pin tooltips show `PWM 25% (output)` when the snapshot pin has `pwm_duty`. The browser mock stores inputs and reports PWM on D9/D5 for `millis_pwm`.
- Templates (menu flyout and panel): `template_load(id, board)` returns `{hex_path, circuit}`; the UI places the starter circuit (blink: LED + 220 ohm on D13) with `store.loadTemplateCircuit`, calls `sim_load_hex`, toasts "Loaded Blink - press Run". `Load hex...` uses `dialog_pick_hex` + `sim_load_hex`.
- Serial: the serial store starts with Shell, `connected` follows `loaded && running`; TX/RX LEDs follow traffic.
- Browser mode: `mockSim.ts` is a deterministic emulator stand-in (Blink: D13 toggles every 0.5 simulated s, serial_hello prints each second); `window.__mockSim.seek(s)` jumps to a moment. `tests/sim.spec.ts` writes `shots/sim-*.png`.
- Note: firmware/blink toggles every 1 ms (Phase 1 sketch), so at 1x the LED reads as a half-bright average; use a low speed to see it blink.
- Rust: `template_cmds.rs` test `blink_template_toggles_d13_and_led_brightness` runs the real backend without a window.

## Real-window self-test (debug facility)

`PINBOARD_SELFTEST=<report.json>` (inert when unset) makes `src-tauri/src/selftest.rs` evaluate `selftest.js` in the real webview ~2.5 s after start. It drives the UI by clicking elements/dispatching pointer events and reads the DOM: start screen, board, menu, Blink template, Run/speed/Stop/Reset, part + wire + Check, Save dialog + rename (files on disk), Program mode (Monaco, edit + Cmd+S, Verify, Upload, blink), close prompt + Cancel. Output next to the report path: `<report>` (steps, ok flag), `.console.log` (console error/warn, onerror, unhandled rejections forwarded by `main.ts` via `log_frontend`), `.dom.html`, `.<step>.png` (macOS `WKWebView.takeSnapshot`, no screen-recording permission needed). The self-test isolates itself: `PINBOARD_CONFIG_DIR` and `PINBOARD_SELFTEST_DIR` default to `<report>.cfg/`, the Arduino IDE bundled arduino-cli is used when `PINBOARD_ARDUINO_CLI` is unset, an unsupported Verify/Upload is reported as skipped, and a watchdog (`PINBOARD_SELFTEST_TIMEOUT_S`, default 300) ends a hung run. Env: `PINBOARD_SELFTEST_DIR` (scratch dir for the saved project), `PINBOARD_SELFTEST_PHASE=reopen` + `PINBOARD_SELFTEST_EXPECT` (JSON `{parts,wires,via}`) with a `.pinboard` CLI argument checks the open-file restore; `PINBOARD_ARDUINO_CLI` points at arduino-cli. Run the built UI with `cargo build -p pinboard-desktop --features tauri/custom-protocol` (a plain debug build loads the dev server URL). The app exits itself when the scenario finishes.

## Status bar speed and known throughput limit

The status bar shows the speed the engine really achieves (`mcycles_per_s / board clock MHz`, clock from `board.toml`), with the requested speed in brackets when they differ, e.g. `1.0x (10x requested)`. It turns amber with the tooltip "limited by CPU" when achieved < 0.9 x requested. Known limit: emulator throughput is roughly 17-37 Mcycles/s in release builds (1-2.3x real time on a 16 MHz board), so 10x (160 Mcycles/s) is unreachable. The hot loop needs optimization; a separate task will do it.

## macOS window note

Tauri's default `titleBarStyle: Visible` sets `NSWindowStyleMaskFullSizeContentView`, so the WKWebView is 32 px taller than the area below the titlebar and the page viewport came out 32 px short (blank band). `tauri.conf.json` sets `"titleBarStyle": "Transparent"` (full-size content off). Self-test step 1 asserts the webview viewport equals the window inner size. The window width can be smaller than 1280 on small screens (clamped to the screen).


## Visual system (professional, calm, not boxy)

Goal: a mature engineering tool (Linear/VS Code/KiCad), not a marketing page. Everything lives in `src/styles/tokens.css`; components use tokens only (no hex in component CSS except brand art, canvas part palettes and the Monaco theme, which needs literal colours and mirrors the tokens).

- **Surfaces:** neutral cool grey. `--bg` (app chrome), `--surface` (panels, bars, dialogs), `--surface-2` (inputs, recessed areas), `--surface-hover`, `--canvas`. Tonal separation first: `--surface-sunken` for wells, `--field` / `--field-hover` as the fill of borderless controls (buttons, inputs, search, selects, board select). Hairline `--border` only where regions meet (top bar/canvas, sidebar/canvas, status bar, program drawer). No outlined control inside another outlined container.
- **Accent:** one teal from the logo: `--accent` (`#00757b` light, `#35b8bd` dark), `--accent-hover`, `--accent-soft`, `--accent-text`. Used for selection, focus ring, primary buttons, slider fill. No purple or indigo anywhere.
- **Signal:** `--signal` = logo amber `#ffb000`, only for the LED and the active-run indicator.
- **Semantic only where meaning exists:** `--success` (Run, ok), `--warn`, `--danger`.
- **Shape and space:** radii 6 / 8 / 12 (`--radius-sm` small items, `--radius-md` controls, `--radius-lg` cards, popovers, dialogs; `--radius-pill` only for true pills: toast chip, toggle track, status chips), spacing `--sp-1..5` (4/8/12/16/24), control height `--ctl-h` 32px, top bar 48px, status bar 28px, panel padding 12-16px.
- **Segmented controls (no box-in-box):** Build | Program and every tab strip (program file tabs, Output/Problems/Monitor/Plotter, serial drawer) are plain text tabs on a borderless track with a 2px `--accent` underline for the active tab. `ModeSwitch` slides one indicator with `transform` (`--dur` 140ms); variable-width strips scale the underline in. Never wrap tabs in a bordered container or give the active tab a border.
- **Controls:** borderless with a `--field` fill, `--field-hover` on hover, 2px accent focus outline; icon buttons have no border (hover tint only). Components panel items are flat rows (hover `--field`, armed `--accent-soft`), search is a filled rounded field with the shortcut as a subtle keycap.
- **Type:** Inter 12-13px UI (`--fs-xs/sm/md/lg`), tabular numerals for sim time, speed and MHz, mono via `--font-mono`.
- **Icons:** lucide only, 16px at stroke 1.75.
- **Elevation:** none for panels. One `--shadow-pop` (hairline ring plus a soft drop, so no border is needed) for floating menus, flyouts, toasts, dialogs, canvas widgets and card hover. `--shadow-sm/md` and `--radius-pill` remain as aliases for `Canvas.svelte` (its floating widgets become pills through the token).
- **Motion:** no lift or scale; only the tab-indicator slide and 140ms hover/colour fades (all disabled by `prefers-reduced-motion`). Focus is a 2px accent outline.
- **No gradients** in chrome (the speed-slider fill is a solid pseudo-element). The only gradients left are the shaded board/part illustrations in `BoardArt`/`PartArt`/`BreadboardArt` (the real-hardware rendering of the canvas, not UI chrome).
- **Start screen:** logo lockup, two borderless board cards on tonal surface drawn in the real board colours (`PALETTES`, `CARD_ART` in `artStyle.ts`), recents list, no hero.
- **Program mode** maps its `--p-*` variables onto the same tokens, so it follows the theme.

`tokens.test.ts` checks WCAG AA contrast of text, accent, semantic and hover/soft surface pairs in both themes, that the Run button text passes on `--success`, and that tokens carry no gradient or purple.

## Instruments (`src/lib/instruments/`)

- A slim 40 px icon rail (`InstrumentRail.svelte`) on the far right of Build mode (last in DOM order, so Tab follows the visual order; the accent bar of the open instrument sits on the rail's left edge) has one toggle button per registered instrument; the open one shows a fold-out (`InstrumentFlyout.svelte`) docked on the canvas's right edge, opening to the left of the rail (overlays the canvas, never shifts the board, never covers the rail, top bar or status bar). The fold-out stops `--flyout-reserve` (150 px, room for two stacked toasts) above the canvas bottom so it never covers the zoom control (bottom right) or the toast stack (bottom centre); its body scrolls when the window is short. One open at a time; the same button, the X or Esc closes it (focus returns to the rail button).
- Registry-driven: `registry.ts` `Instrument {id, label, icon, panel, order, onOpen, onClose}`. A new instrument (the oscilloscope) is one folder that calls `registerInstrument` plus one import line in `all.ts`. Open state lives in `host.svelte.ts`.
- Multimeter (`multimeter/`): DC voltage only (no current, no resistance). Two probe chips (red +, black -) are dragged out of the panel onto any board pin, breadboard hole, part pin or wire end; they snap with the wire tool's `wireTarget` (the canvas registers it in `host.ts`) and are drawn by `ProbeLayer.svelte` (an overlay inside the canvas SVG). A probe stores the wire end it sits on, so it follows moved boards, breadboards and parts. Drag a marker to move it; drop it on the panel, the x button or "Clear probes" to remove. The readout (`format.ts`: 4 significant digits, V/mV, tabular figures, fixed width) shows `V(+) - V(-)`: `- -` until both probes are placed, `-` without a loaded simulation, `open` on a floating net.
- Active only while open: opening sends `sim_probe_set` with the placed nodes, closing hides the overlays and sends an empty list (the engine then reports nothing). Probes keep their last positions and are restored on reopen (until the project closes). Node keys are the core `Node` JSON (`measure.ts` `probeKey`).
- Tests: `format/measure/probes.test.ts` (vitest), `tests/multimeter.spec.ts` (Playwright, mock sim feeds `probe_voltages`; shots `shots/multimeter-*.png`). The real UI-JSON -> engine path is `sim_cmds.rs` `probe_voltages_follow_the_blink_circuit`.

### Instruments: oscilloscope (`instruments/oscilloscope/`)
- One module folder plus `import './oscilloscope'` in `all.ts`. Only framework change: optional `width` on `Instrument` (the flyout is 372 px for the 340 x 220 screen). `probes.svelte.ts` gained `ch1`/`ch2`, an `owner` (whose markers the overlay shows) and a `listener`; the multimeter behaves as before.
- Panel: canvas screen (10 x 8 divisions, retina-backed, tokens `--scope-*`), CH1 (yellow) / CH2 (cyan) with enable, draggable tip chip (same drag and snapping as the multimeter probes), V/div 10 mV..5 V and position per channel, Time/div 1 us..5 s (default 5 ms), DC coupling only, trigger source / edge / level (draggable marker or numeric), Auto / Normal / Single (+ Arm), Run/Stop. All channels measure against board GND (`ref: GND`). Readouts (Vpp, Vmax, Vmin, frequency, duty) are of the trigger source over the displayed window.
- The time axis is SIMULATION time (footer tooltip): the speed slider changes only how fast it passes.
- Acquisition exists only while the fold-out is open and an enabled channel has a placed tip: `scopeState.svelte.ts` sends `sim_trace_set`, pulls `sim_trace_pull` at ~30 Hz for a window of 2 x span (trigger point one division from the left), and sends an empty list on close. Stop freezes the display (the engine keeps recording); a new trace epoch (reset / load) clears it. Pure, tested maths: `measure.ts` (`findTrigger`, `timing`, `stats`), `plot.ts` (`stepPath`), `ranges.ts`.
- Small windows: the fold-out is capped to the canvas area with a sticky header and a scrolling body; below 700 px of viewport height the scope tightens its spacing and hides the footnote (at 900 x 600 every control fits without scrolling). Single arms at the engine's time on the next pull, not at a stale cached time.
- A bare driven pin reads its level (5 V / 0 V, VCC with INPUT_PULLUP, open only for a floating input) and the scope on D1 (TX) shows Serial frames with exact bit edges (see `desktop-backend.md`). Known limits: SPI (SCK/MOSI) and TWI (SDA/SCL) are not driven on the pin bus yet.
- Tests: `measure/ranges/plot/scope.test.ts`, `tests/oscilloscope.spec.ts` (mock sim serves `traceWave` signals; shots `shots/oscilloscope-*.png`).

## Keyboard shortcuts (`src/lib/keys.ts`)

Plain-key shortcuts are inert while the focus is in an input, textarea, select, the Monaco editor or a dialog (`isTypingTarget`), and with Cmd/Ctrl/Alt/Shift held. Build-mode keys live in `Canvas.svelte` `onkey`; Program-mode keys in `ProgramMode.svelte`; app-wide ones in `App.svelte` and `Shell.svelte`. Tooltips show the keys (Undo, Redo, Wire, Build/Program tabs, Verify, Upload). Mod = Cmd on macOS, Ctrl elsewhere.

| Shortcut | Action | Old egui app | Now |
|----------|--------|--------------|-----|
| W | Start/stop wire mode (same as the palette Wire entry); W again or Esc cancels | yes | restored |
| Esc | Cancel drawing, then disarm tool/part, then clear selection; closes dialog/menu/instrument | yes | kept |
| R | Rotate selected part/breadboard, or the armed one | yes | kept |
| Delete / Backspace | Remove selection | yes | kept |
| Mod+Z, Mod+Shift+Z, Mod+Y | Undo, redo | yes | kept |
| Mod+D | Duplicate selection | no | kept (new) |
| Mod+1 / Mod+2 | Build / Program mode | yes | restored |
| Mod+R / Mod+U | Verify / Upload (Program mode only) | yes | restored |
| Mod+N / Mod+O / Mod+S | New, Open, Save project (Mod+S in Program also saves the open file) | no | kept (new) |
| Mod+K | Focus palette search | no | kept (new) |
| Space | Run / pause the simulation | no (was: hold Space and drag to pan) | kept; pan with a drag on empty canvas, wheel, or middle/right drag |
| F (fit) | none in the old app; use the Fit button | no | not added |
