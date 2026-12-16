# Pinboard Roadmap

An open-source, desktop Arduino simulator for learning and professional use.
Users pick a board, build circuits on a breadboard, and run sketches written in the Arduino IDE through a virtual serial port.

## Guiding decisions

- **Language:** Rust for the emulator core and the desktop app.
- **Platforms:** Windows, macOS, and Linux.
- **Fidelity:** Cycle-accurate timers and serial. Other peripherals are behavior-level at first.
- **Boards in v1:** Arduino Uno (ATmega328P) and Arduino Mega 2560 (ATmega2560).
- **Components:** Stored as folders in a `components/` directory, each with an editable `component.toml`.
- **IDE:** Arduino IDE 2.x.
- **License:** Core crate dual-licensed MIT or Apache-2.0. Desktop app under GPL-3.0.
- **Repository:** Personal GitHub account.

## Phase 0: Board data

**Goal:** A verified, editable definition for each board, stored as data rather than code.

- [x] Define the board file format, e.g. `boards/uno/board.toml` and `boards/mega2560/board.toml`.
- [x] Collect voltages, flash, SRAM, and per-pin current from the ATmega328P and ATmega2560 datasheets.
- [x] Collect the pin functions from the official pinout PDFs: digital pins, PWM channels and their timers, analog channels, UART/SPI/I2C pins, and external interrupt pins.
- [x] Collect the physical layout for the 2D view: header positions and board dimensions.
- [x] Cross-check each value against two sources.

**Known details to verify:**

- Mega: 54 digital pins. Analog inputs A0–A15 map to digital pins 54–69.
- Uno: 14 digital pins and 6 analog inputs.

**Already confirmed from official Arduino pages:**

| Field | Uno Rev3 | Mega 2560 Rev3 |
|---|---|---|
| Microcontroller | ATmega328P | ATmega2560 |
| Digital I/O pins | 14 | 54 |
| PWM pins | 6 | 15 |
| Analog input pins | 6 | 16 |
| Clock | 16 MHz | 16 MHz |
| EEPROM | 1 KB | 4 KB |
| Serial ports (UARTs) | — | 4 |

**Status (2026-11-23):** Phase 0 complete. Both boards load from `boards/<name>/board.toml` (format: `docs/board-format.md`), pin counts match the datasheets, 12 + 9 + 8 tests pass. Reference downloads live in `reference/` (gitignored); per-value sources in `reference/verification.md`.

**Still single-source (listed in each file's `unverified`):** board outline and header positions (Eagle files only), 3.3 V pin 50 mA, VIN ranges (7-12 V recommended vs 6-20 V; 20 V is an absolute max), Mega D0 UART role and D1 PWM label conflicts. The format has no fields yet for USB voltage, temperature or max power.

**Decisions:** VIN recommended 7-12 V, limit 20 V (separate fields). Mega D0/D1 are not PWM (Arduino core, 15-PWM count). Crate is `pinboard-core` (lib `pinboard_core`). No git remote yet; merges are local squash merges.

**Open items:** replace `core/LICENSE-APACHE` stub with full text before Phase 7; ATmega328P datasheet is the older Atmel copy and the instruction set manual is from a third-party mirror (Microchip returned 403); re-check against official pages. `avr-gcc`, `avrdude`, `arduino-cli` not installed (needed for Phase 1 blink hex).

**Done when:** Both boards load from their files, and their pin counts match the datasheets.

## Phase 1: CPU core

**Goal:** Run compiled firmware on the emulated chip.

- [x] Create the `core` crate with no GUI dependencies.
- [x] Implement the instruction set from the AVR Instruction Set Manual (DS40002198).
- [x] Load `.hex` files into flash, using memory sizes from Phase 0.
- [x] Test each instruction group against avr8js or simavr running the same program. (`tools/avr8js-oracle`, 2700 cases; avr8js has H-flag bugs, masked per manual)

**Done when:** A blink program runs on both the Uno and Mega configurations. **DONE 2026-11-23:** real compiled blink (`firmware/`) runs on both. Leftover chores: `Cpu::new` reject flash < 2 bytes, SPM stub (Phase 6).

**Status (2026-11-23):** All ATmega instructions implemented and unit-tested (DES and SPM intentionally left `Unimplemented`; XCH/LAS/LAC/LAT are XMEGA-only so Illegal; ELPM/EIJMP/EICALL Illegal on Uno). Hand-assembled blink runs on both configs. Open: real compiled blink `.hex` (in progress; toolchain found in the user's Arduino IDE install: `~/Library/Arduino15` avr-gcc 7.3.0 + AVR core 1.8.6 + bundled arduino-cli, nothing to install), SPM stub (Phase 6), `Cpu::new` reject flash < 2 bytes. Decision: the AVR manual beats avr8js where they disagree (H flag on SUB/NEG, Z on FMULSU).

## Phase 2: Peripherals

**Goal:** The chip's I/O behaves like real hardware.

- [x] GPIO.
- [x] Timer0, which drives `millis()` and `delay()`.
- [x] The other timers.
- [x] USART for serial output, plus interrupts.
- [x] ADC and PWM.
- [x] I2C and SPI.

Each peripheral gets tests against the reference emulator.

**Done when:** `Serial.println` output, `analogWrite`, and `millis()` match the reference. **DONE 2026-11-23:** real compiled firmware (`firmware/`, `core/tests/e2e_firmware.rs`) verified on Uno and Mega; mutation-tested by the reviewer (e2e tests need `cargo test --release`).

**Phase 2 follow-ups (cleanup queue):**
- PERFORMANCE: DONE 2026-11-23 (idle tick skipping, decode cache, LTO): Uno ~42 Mcycles/s (2.6x real time), Mega ~26 (1.6x). More headroom later: inline execute, next-event schedule for timers (Peripheral trait change). Release profile uses unwinding (no panic=abort) so the GUI can survive an emulator panic.
- adc_read e2e: make 2.5 V check exact (512) to catch scale off-by-one; fix BYTE_CYCLES comment (Arduino uses U2X UBRR 207).
- USART: no RX while RXEN=0 (drop host bytes), DOR cleared only when FIFO drained, debug_assert on index, tests for UBRR mid-frame / TXEN=0 / UCSRA RMW.
- Timer16: ICFn in mode 14 one clock early; noise canceler samples per timer clock.
- PinBus: make `Pin.override_level` private. SpiBus/TwiBus attach on borrowed cell silently drops: add comment.
- ADC temp-sensor test float-luck (352): use tolerance.
- SPM stub (Phase 6); GPIO PUD bit not modelled; Timer2 async (AS2) and ext clock (T0/T1) not modelled; SPI/TWI do not drive pins yet (breadboard wiring).

## Phase 3: Breadboard and components

**Goal:** Parts can be placed on a grid and react to pins.

- [x] Breadboard model: rows, columns, power rails, and the center gap, with net calculation.
- [x] Component loader: scan the `components/` folder and parse each `component.toml`.
- [x] Built-in behaviors: `led`, `pushbutton`, `resistor`, `jumper`.
- [x] Grid placement rules: the board and breadboard snap to grid cells.

**Done when:** An LED wired through a resistor lights when its pin goes high. **DONE 2026-11-23:** `core/tests/e2e_circuit.rs` runs real blink firmware on Uno and Mega with LED+220 ohm on an 830 breadboard (DC solver in `core/src/circuit/solver.rs`, ~20-27 us per solve). Future work: INPUT_PULLUP pushbutton e2e with real firmware (needs a new sketch), LED over-current flag, 5-hole rail segmentation, `Netlist::net_of` caching.

**Phase 4 interpretation (2026-11-23, for the shareholder to correct):** 'code panel' = load a compiled `.hex` (plus view of its sketch source when available) and show program info; compiling sketches stays in Arduino IDE (Phases 5-6 upload through the virtual port). The emulator runs on its own thread (Mcu is single-threaded); the UI talks to it over channels.

## Phase 4: Desktop app

**Goal:** A usable app with the Pinboard layout.

- [ ] egui window with a canvas for the 2D build.
- [ ] Board selector, code panel, and run/stop control.
- [ ] Drag-and-drop placement of components from the library.
- [ ] Serial monitor panel for the emulated port.

**Done when:** A student can pick a board, wire an LED, and run a sketch inside the app.

## Phase 4b: UI overhaul and in-app programming (shareholder redirect, 2026-11-23)

The first run of the app showed the UI is far from the intended product. Requirements (verbatim intent):
- R1 The board must LOOK like the real Arduino: use the official design files (Eagle `.brd` in `reference/arduino/`, Arduino hardware is CC BY-SA: record attribution) rendered as vector art; no store photos.
- R2 The breadboard is a COMPONENT you place and draw with (several, movable, sizes), not a fixed object.
- R3 Jumper wires must connect to Arduino header pins (bug: only breadboard holes worked).
- R4 Remove the 'Program' side panel. A top-level mode switch: **Build** (the canvas) and **Program** (an Arduino IDE 2 style environment). Build mode also adopts the Arduino IDE 2 look.
- R5 Program mode has the same functions as the simple Arduino IDE: sketch editor, Verify/Upload, output console, **Serial Monitor** and **Serial Plotter**.
- R6 Two ways to program the virtual board: (A) the real Arduino IDE sending a sketch through the virtual COM port (Phases 5-6), and (B) everything inside Pinboard (edit, compile, upload to the virtual board).
Decisions taken by the CEO (correct if wrong): in-app compile uses `arduino-cli` found on the machine (IDE-bundled or PATH or env var; never auto-installs cores without consent); arduino-cli is GPL-3.0 and run as an external tool; Arduino IDE 2 look is imitated (layout, dark/light theme), not its logos.
Epics: E1 app shell and design system (modes); E2 board art from Eagle; E3 breadboard as placeable component (core multi-breadboard) + wire tool fixes; E4 program mode: editor and sketches; E5 toolchain backend (arduino-cli); E6 serial monitor + plotter in program mode; E7 upload-to-virtual-board; then Phases 5-6 for path A.


### Phase 4c: product redesign requirements (shareholder, 2026-11-23 evening; framework DECIDED: Tauri 2)
- Start screen: pick a microcontroller from cards (Uno, Mega 2560 for now) plus recent projects/open project; no board switcher in the top bar; a menu item returns to the start screen.
- Top bar: menu button with the app logo at the far left (placeholder logo for now; holds New/Open/Save/Templates/Examples/Load hex...); Fit/Undo/Redo/Check in the middle; Run/Stop/Reset, speed (0.01x to 10x, log slider) and theme toggle at the right. Remove the hex path box and the Jumper wire part: the Wire tool is a normal entry in the Components panel.
- Components: search field with left-aligned text and the shortcut (Cmd+K) right-aligned; templates live in a 'Templates' menu with a hover flyout to the right.
- Wires: thicker, black squared Dupont-style ends, ONLY horizontal/vertical segments (90 degree bends). Remove tiny pin-name labels on the board art (tooltip is enough). Smooth text scaling on zoom (no jitter), fix 'ANALOG IN' overlapping a mounting hole. Board art needs a more unified art style; on-board L/TX/RX/ON LEDs should follow pin/serial activity. A part whose legs share one strip must explain the short ('LED legs share a strip').
- Program mode: resembles the Arduino IDE code editor only (tabs .ino/.c/.h, Verify/Upload, board dropdown, Output, Serial Monitor, Serial Plotter). NO Sketchbook or Boards Manager. First time in a project: everything greyed out and asks 'Enable program mode for this project?' (Enable = internal programming owns the virtual board and releases/does not expose the COM port to the Arduino IDE; Keep disabled = back to Build). A switch at the top disables it again at any time (state saved) so the real Arduino IDE can connect through the virtual COM port. Most users build the circuit and then use the official Arduino IDE.
- Project = a folder (VS Code style): `<Name>/<Name>.pinboard` (project file: name, description, controller, simulation settings, program-mode flag; double-click opens), the schematic file for Build mode, and the user's source files (.ino, .c, .h, .cpp). Folder and .pinboard name must match; folders are copyable/renameable (rename both); files pasted into the folder (.c/.h) are picked up like in the Arduino IDE. New project via menu: choose controller, name, optional description, location -> creates the folder.

### Phase 8: Tauri migration (DECIDED 2026-11-23: all in on Tauri 2, no spike)
Stack: Tauri 2 + Vite + Svelte 5 + TypeScript, SVG canvas, Monaco editor, uPlot; Playwright headless screenshots as the visual feedback loop for every UI worker. Rust side: `core` (unchanged), new egui-free `engine` crate (emulator thread, controller, toolchain, project format, placement; GPL-3.0), `desktop/src-tauri` (thin command/event glue), `desktop/ui` (frontend). Old `app` (egui) stays until the Tauri UI reaches parity, then is deleted.
- [x] T1 `engine` crate extracted from `app` (no egui).  [x] T2 `desktop/` scaffold: shell, theme tokens, start screen, Playwright screenshot loop.
- [x] T3 project folder format in `engine` (`<Name>/<Name>.pinboard`, schematic file, sources, recent list).
- [x] T4 board SVG renderer (merged) and T5 backend commands (projects, sim bridge, startup open; merged). [x] T6 breadboard+parts+components panel (merged); [x] T7 wires (merged). [x] T8 Program mode; [x] T9 live simulation display (feat/tauri-live-sim: Run/Stop/Reset/speed, LEDs, board LEDs, buttons, templates, Load hex). Next: T9 live simulation display + Run/Stop/Reset/speed + templates loading; T10 start screen/menu actions/new-project dialog/recent; T11 real-window pass (done: self-test mode, see docs/desktop-ui.md); T12 board-art unification polish; then T9b old text board art items. OLD LINE: T4 board SVG renderer (art.json -> SVG), pan/zoom, pin hover; T5 breadboard + parts + orthogonal Dupont wires; T6 palette (search, Templates flyout, Wire entry); T7 simulation wiring (run/stop/reset, speed 0.01-10x, LEDs, board LEDs); T8 Program mode (enable flow, Monaco editor, verify/upload, serial monitor, plotter).
- [ ] T9 delete `app`; Phase 5/6/7 continue on top.

## Phase 5: Virtual serial ports

**Shareholder decisions (2026-11-23):** (1) The virtual port MAY advertise Arduino's USB IDs (2341:0043 Uno R3, 2341:0042 Mega 2560 R3) so the IDE auto-detects the board (risk noted: impersonates Arduino's vendor ID for a virtual device; revisit before public release; DECIDED 2026-12-16: opt-in, default off). (2) Windows: com0com virtual pair with documented manual install (no paid certificate; verify com0com license/signing status). (3) macOS/Linux: a user-level Arduino pluggable-discovery platform installed into the sketchbook `hardware/` folder by the app via a one-time Install step (no root); prototype in a SANDBOX sketchbook only, never the user's real one. Research: `docs/serial-ports-research.md` (pty slaves are not listed by go-serial; pluggable discovery is the route; macOS ptys carry no DTR so upload reset must come from the first STK500 sync bytes).

**Goal:** The IDE and other apps can talk to the emulated board through a normal port.

- [ ] macOS and Linux: pseudo-terminal pairs.
- [ ] Windows: a virtual COM pair driver, with setup documented.
- [ ] List all serial ports in the app, and allow connecting to ports used by other apps.
- [ ] Test board detection in Arduino IDE 2.x, since virtual ports lack the USB IDs the IDE uses to identify boards.

**Done when:** IDE 2.x shows the virtual port, and the serial monitor receives output.

## Phase 6: IDE upload

**Goal:** Clicking Upload in the IDE programs the virtual board.

- [ ] Implement the bootloader protocol the IDE uses to upload, for both boards.
- [ ] Write uploaded data into emulated flash and restart the program.

**Done when:** An upload from the IDE runs on the virtual board with no manual `.hex` loading.

## Phase 7: Release

**Goal:** Public, installable builds.

- [ ] Installers for Windows, macOS, and Linux.
- [ ] Code signing and notarization.
- [ ] Contributor guide, component format documentation, and an example component.
- [ ] Publish under the personal GitHub account with the license split above.

## Open questions

- Whether to add a scripting option for custom component behavior after the built-in behaviors exist.
- Which Mega peripherals to prioritize if Phase 2 runs long.

### Phase 8 status (2026-11-24)
Merged: T1-T12 (engine crate, scaffold, project folder, board canvas, backend commands, breadboard/parts, wires, Program mode, live simulation + classic Blink, project flows, real-window pass + self-test mode, emulator throughput ~6x with batched peripheral ticks + timer equivalence tests), UI polish batch, unified board art, README/CONTRIBUTING/docs, `npm run tauri dev` launch fix, potentiometer + PWM duty, egui `app/` crate removed (baud helpers, plotter logic, E12 units, part inspector and contrast tests ported).
In review/pending: virtual serial port + STK500 bootloader (feat/virtual-serial-port), release engineering (chore/release-engineering: icons, bundle config, CI/release workflows, About dialog).
Known open items: Windows/Linux builds unverified; real Arduino IDE end-to-end unverified; mouse/keyboard testing by the shareholder pending; Windows com0com app side; signing needs shareholder accounts (paid: ask first); title bar follows in-app theme not OS; 10x speed not reachable (achieved speed shown honestly); CLAUDE.md still says "Desktop app is egui" (shareholder's file, not edited); pot knob position not persisted; ADC truncation (255 at 0.25); stray untracked root package-lock.json from a worker run.

### Phase 9 status (2026-12-02): components, UI redesign, logo
Merged to main since Phase 8 status: virtual serial port + STK500v1/v2 bootloader (avrdude 8), Arduino IDE visibility + pluggable monitor sidecar, Run/Pause/Stop controls, zoom-lag + wire snapping fixes, breadboard/Dupont art, logo (layers mark for menu button, lockup elsewhere, app icons), professional UI restyle (neutral surfaces, teal accent, no gradients), component hitbox fix + unified data-driven hitbox/rotation test rules, part registry refactor (core `parts/<type>.rs` auto-registered by build.rs, UI `parts/<id>.svelte` art modules, SetInput, part_outputs plumbing to UI), K1 solver (diode/zener, switch, node-referenced source), lucide deep-import plugin (test speed), input-bar pointer fix.
Parts on main (27 component folders): resistor, led, potentiometer, pushbutton, jumper; diode, schottky, zener; switch-toggle, switch-slide, dip-switch-8, tilt-switch; tmp36, ldr, ntc-10k; trimmer, slide-pot; rgb-led (+common-anode), led-bar; keypad-4x4, joystick; seven-segment (+anode), seven-segment-4digit; buzzer-active, dc-motor.
Plan: docs/component-catalog.md (waves, K2-K8 solver capabilities). Next candidates: multimeter + oscilloscope probe, battery/7805, K2 (floating source) -> capacitor/transistor/relay, K5 timing -> servo/74HC595/HC-SR04/encoder, K6/K8 -> LCD/OLED/NeoPixel/audio.
Open polish: LED-bar/RGB white halo faint on cream breadboard; lucide plugin multi-line import sourcemap (append newlines); wheel over input bar zooms canvas; delete-part-while-running outputs test; engine placement.rs Geom unused outside tests (delete); zener rz/Schottky vf UNVERIFIED (need two datasheet sources); SerialPanel unused .warn; plot colours not tokenised; board/breadboard art still shaded (realism, shareholder may want flatter); canvas compat aliases (--radius-pill, --shadow-md) to remove; pushbutton bounce (K5); catalog `ir-receiver` K5/K8 mismatch.
Unverified: packaged-app e2e, Arduino IDE GUI monitor, Esc in real full-screen window, real-mouse lag at high zoom, Windows/Linux builds, signing/notarization (needs paid accounts: ask first).

### Phase 9 update (2026-12-03)
Merged since the 2026-12-02 status: palette hints (2-line clamp + tooltip + aria-description) and placeable-parts test; K2 floating sources (battery element) + battery-9v/2xaa/4xaa/cr2032 + power-supply (32 component folders); instruments framework (left rail + fold-out, registry-driven) with multimeter (DC volts only, probes on any pin/hole/wire, active only while open; engine Command::SetProbes / Snapshot.probe_voltages / sim_probe_set, O(1) net_of) and oscilloscope (2 channels, exact-edge engine trace ring buffers, trigger Auto/Normal/Single, Vpp/f/duty; Command::SetTrace, sim_trace_set/pull); modern UI pass (underline tabs instead of box-in-box segmented controls, borderless filled controls, tonal separation, radii 6/8/12/pill, one focus ring, restyled canvas widgets + instruments, tablist keyboard + ARIA); modal dialog focus trap; editor focus ring keyboard-only; placed probe chips legible.
Test builds on the Desktop: Pinboard-test-6.dmg (27 parts, restyle 1), Pinboard-test-win.exe (cross-built NSIS, unverified: nothing run on Windows, no virtual serial port on Windows). dmg/exe 7 pending (instruments + batteries + modern UI).
In flight: feat/pin-drive-visibility (bare driven pins read their level in instruments; USART TX routed to D1/TX1-3 with exact bit timing).
Open follow-ups: dialog restore-focus on backdrop close and menu-opened dialogs; hide rest of app (inert) behind modals; Monaco Tab traps keyboard (Esc-Tab pattern); probes keyboard placement; multimeter Tab order; narrow-window fold-out coverage; lucide plugin multi-line import sourcemap; clippy lints reported on newer toolchain (check main); zener rz/Schottky/battery internal resistances UNVERIFIED (need two sources); 9V terminal +/- marks small; release-engineering branch (chore/release-engineering) still unmerged; GitHub remote/signing/notarization need shareholder accounts.
Next component waves (docs/component-catalog.md): K3 (BJT/MOSFET/op-amp) -> transistors, LM7805; K4 time-domain -> capacitor/inductor/555; K5 timing -> servo, 74HC595/165, HC-SR04, encoder, pushbutton bounce, passive buzzer (K8 audio); K6/K8 -> LCD/OLED/NeoPixel/DHT/IR.

### Phase 9 update (2026-12-05)
Merged: bare-pin driven levels + USART TX on the pin bus (cycle-exact, UMSEL-gated); K3 active devices (BJT, MOSFET, op-amp with 30/20 mA output limits, LM7805) + 2N2222/BC547/2N3906/2N7000/IRLZ44N/IRF9540/LM358/LM7805 with TO-92/TO-220/DIP-8 art and pin letters; K5 timing infrastructure (timed parts: edge history in, scheduled edges out; split-independent run clamp; edge-log released when the timed circuit is dropped) + servo, 74HC595, HC-SR04, rotary encoder, pushbutton bounce (opt-in); palette: explicit category order, collapsible sticky sections, legible disabled Run; dialog focus trap; editor focus ring keyboard-only. 44 component folders / 48 palette entries.
Test builds on the Desktop: Pinboard-test-7.dmg (before K3/K5/serial-on-D1), Pinboard-test-win.exe (old). dmg 8 / exe 2 requested.
Open follow-ups: K3: add a test for 'never straight into the opposite op-amp limit' (coverage gap); multistable op-amp circuits settle in a different valid state vs earlier model (3.5% rounding diffs); K5: more parts (74hc165, pir, dht, ir-receiver, neopixel, lcd, passive buzzer needs K8 audio); 250 kbaud nonstop TX costs 8.7% emulator speed (observer-only edge events deferred); SPI/I2C pins not driven; heading click during active search flips stored state silently; Run/Undo `toHaveJSProperty('disabled')` assertion; HC-SR04 encoder position range 0-100 detents; Monaco Tab traps keyboard (Esc-Tab); dialog focus restore on backdrop close and menu-opened dialogs; 'Sensors' palette category empty (sensors live under Input); LED-bar/RGB white halo faint; 9V terminal marks small; K4 (capacitor/inductor/555), K6 (I2C/SPI devices), K8 (audio/framebuffer) not started; release-engineering + GitHub remote + signing/notarization + Windows virtual COM driver need shareholder decisions/accounts. Leftover scratch: several agent worktrees under .claude/worktrees (13+ GB) could not be cleaned by their agents (permission denied): ask shareholder before deleting.

### Phase 9 update (2026-12-16): builds + publication prep
Builds on the Desktop (all unverified at runtime: nothing launched): Pinboard-test-9.dmg (arm64), -9-intel.dmg (x86_64), -9-universal.dmg, Pinboard-test-win-2.exe (NSIS, cross-built with cargo-xwin, unsigned, no virtual COM port on Windows), Pinboard-test-linux-arm64.deb + -aarch64.AppImage (built in a colima/ubuntu 22.04 container; x86_64 Linux needs CI). Universal macOS needs PINBOARD_UNIVERSAL=1 (tmp/test-dmg-9-universal build.rs change is NOT on main: needs a reviewed PR).
Merged: licence files (GPL-3.0 root, MIT/Apache core), NOTICE, THIRD_PARTY_LICENSES.md, deny/REUSE configs, SECURITY, CoC, issue templates, docs/legal-audit.md; clippy 1.100 lints fixed (NOTE: run 1.100 with `env PATH=$HOME/.rustup/toolchains/stable-aarch64-apple-darwin/bin:$PATH`, rustup's cargo otherwise picks Homebrew's rustc/clippy 1.94); Linux polish (per-OS sketchbook default honouring ~/.arduinoIDE/arduino-cli.yaml, shared-mime type, DEP-5 copyright, root-safe test).
PUBLICATION DECISIONS PENDING (shareholder): D1 strip Arduino branding strings from board art; D2 name 'Pinboard' (+tagline) vs rename, run USPTO/EUIPO class 9/42 search; D3 Arduino VID/PID 0x2341 (in discovery/state.rs): opt-in default off recommended + manual IDE run; D4 firmware hex policy (build in CI); D5 publish main only + rewrite author email to noreply (needs numeric GitHub id; git filter-repo on a fresh clone); D6 DCO; D7 signing (unsigned pre-release first); D8 LICENSE-MIT holder name; D9 keep docs/legal-audit.md public or not. No push / no remote / no GitHub repo created.
Before publishing: merge chore/release-engineering (About dialog, release.yml) after re-review; add rust-version 1.94 + CI lane on latest stable; Linux x86_64 + Windows/macOS signed builds via GitHub Actions; deb file mappings untested; Cmd+R reload in Build mode unchecked; clean ~19 GB of leftover agent worktrees (permission was denied to agents: needs shareholder OK).
Small leftovers: YAML sketchbook parser: BOM, nested user: under sub-keys, backslash escapes in double-quoted values (non-blocking).
