# Component catalog and plan

Engineering plan for "build way more components". Docs only. It says what a component costs today,
how to make components self-contained so many workers can add them in parallel, which parts to
build, in which order, and how to accept and verify each one.

Related: [adding-a-component.md](adding-a-component.md) (the current how-to, to be rewritten by
refactor task R1 below), [component-format.md](component-format.md), [circuit.md](circuit.md),
[peripherals.md](peripherals.md).

## 0. How a component exists today (end to end)

| Layer | What exists | File |
|-------|-------------|------|
| Data | `components/<name>/component.toml`: meta, `[[pins]]`, `[footprint]`, `[behavior] type = ...` | `components/*/` |
| Parse | closed `enum Behavior` (resistor, led, pushbutton, potentiometer, jumper, custom) with `deny_unknown_fields` | `core/src/circuit/component.rs` |
| Model | closed `enum Kind` plus `kind_of()` match and `elements()` match, mapping a component to solver `Element`s | `core/src/circuit/behavior.rs` |
| Solver | DC nodal analysis. Elements: `Resistor`, `Led` (piecewise-linear diode), `Thevenin` (source to ground, used for MCU pins). Static solve on pin changes (`Circuit::update_mcu`), ~20-27 us | `core/src/circuit/solver.rs`, `circuit.rs` |
| Per-part state | only `pressed: bool` and `position: f64` on `PlacedPart` (`set_pressed`, `set_position`) | `circuit.rs:117-119,299-330` |
| Outputs | `led_brightness`, `component_ma`, `net_voltages`, overcurrent, floating nets | `CircuitState` in `circuit.rs` |
| Engine | commands `SetButton`, `SetPosition`, `SetCircuit`; snapshot carries brightness | `engine/src/emulator.rs:93-107` |
| Tauri | `COMPONENT_TOMLS` include_str! list + length + test; `component_library`; `set_input` | `desktop/src-tauri/src/circuit_cmds.rs:194`, `sim_cmds.rs:107` |
| UI palette | built from `component_library()`; browser mode globs `@components/*/component.toml`; `ICON` map keyed by behavior type | `ComponentsPanel.svelte:20`, `circuit/mock.ts:26` |
| UI art | one `{#if kind === ...}` chain in `PartArt.svelte` (led, resistor, pushbutton, potentiometer, fallback grey box) | `canvas/PartArt.svelte` |
| UI interaction | `Canvas.svelte` hard-codes `component === 'potentiometer'` (knob drag at 621 via selPot; pot slider at 754, not a pressed check) and `sim.pressed` for buttons | `canvas/Canvas.svelte:408,621,682,754` |
| MCU side | TWI and SPI exist with host-side attach handles (`McuHandles.twi`, `.spi`); USART host side; ADC reads `pins.read_analog` | `docs/peripherals.md:69-71` |

Not in the solver today: capacitors, inductors, floating voltage sources, transistors, dependent
sources, any time-domain behavior, pin edge timestamps, timed pin driving, display or audio
output channels.

### Files every new component edits today (the conflict list)

1. `components/<name>/component.toml` (own file, fine).
2. `core/src/circuit/component.rs` `Behavior` enum (SHARED, new type only).
3. `core/src/circuit/behavior.rs` `Kind`, `kind_of`, `elements` (SHARED, new type only).
4. `desktop/src-tauri/src/circuit_cmds.rs` `COMPONENT_TOMLS` array, its length, and the `names` assertion in the test (SHARED, EVERY component).
5. `core/tests/circuit_component.rs` `lib.len() == N` and name list (SHARED, EVERY component).
6. `desktop/ui/.../canvas/PartArt.svelte` `{#if}` chain (SHARED, every component with art).
7. `desktop/ui/.../ComponentsPanel.svelte` `ICON` map (SHARED).
8. `canvas/Canvas.svelte` interaction special cases, `engine` commands, `sim_cmds` input mapping (SHARED, interactive parts).

Items 4, 5, 6, 7 are edited by every component. With 10+ parallel workers they conflict on every
merge. Items 2, 3, 8 conflict for every new behavior type. The refactor below removes all of them.

## 1. How to add a component (target state, after the refactor)

A new component is a set of NEW files only. No existing file is edited. A worker that has to edit
a shared file has found a gap in the registry: stop and report it.

### Checklist

1. Folder `components/<id>/component.toml` (id lowercase, digits, hyphens; equals `component.name`).
   Pins positions on the 2.54 mm grid; `[behavior] type = "<model>"` plus the model's own keys.
   Add `icon.svg` only if the palette needs one (optional).
2. Core model, only when `type` is new: `core/src/circuit/parts/<type>.rs`. Exports
   `pub static PART: PartType` (type name, `parse`, `build`). Auto-registered by `core/build.rs`
   (see 1.1). Many components can share one type (resistor, LDR, NTC are all `resistor`-family
   with different TOML defaults and inputs): prefer a TOML-only component when an existing type
   fits.
3. Core test: `core/tests/part_<id>.rs` (one file per component, auto-discovered by cargo, uses
   `core/tests/common/mod.rs` helpers: build a circuit on a breadboard, drive pins, solve, assert).
4. UI art: `desktop/ui/src/lib/parts/<id>.svelte` (see 1.2, "How to add a part (UI side)"). Only if the default art for the
   behavior type is not right. Fallback art exists, so a TOML-only part is already placeable.
5. UI test: `desktop/ui/src/lib/parts/<id>.test.ts`, calling the shared per-component spec
   (hitbox, pins at hole centers, no overflow, rotation). That generic spec is added by branch
   `fix/component-hitboxes`; do not duplicate it, just register the id with it.
6. Docs: one section `docs/components/<id>.md` is optional; the TOML `description` first sentence
   is the palette hint. Do not edit `docs/index.md`, `ROADMAP.md`, or this catalog. Status is
   tracked by the CEO in `ROADMAP.md`.
7. Run: `cargo test --workspace`, `cargo clippy --workspace -- -D warnings`, `cargo fmt --check`,
   `cd desktop/ui && npm test`, `npm run shots` and look at the art (section 3).

### 1.1 Core registry design (task R1)

Problem: `Behavior`, `Kind`, `kind_of` are closed enums, so each new type edits three shared spots.

Design:
- `Behavior` becomes `{ type: String, params: toml::Table }` (serde flatten). JSON sent to the UI
  keeps the same shape (`{type, ...params}`), so the UI and `ComponentInfo.behavior` do not change.
- `core/src/circuit/parts/mod.rs` contains only
  `include!(concat!(env!("OUT_DIR"), "/parts_gen.rs"));`. `core/build.rs` scans
  `src/circuit/parts/*.rs` (skipping `mod.rs` and files starting with `_`), emits `pub mod x;` for
  each and `pub static PARTS: &[&PartType] = &[&x::PART, ...]`, and sets
  `cargo:rerun-if-changed=src/circuit/parts`. Adding a file adds a type; nothing else changes.
  (Alternative with the same effect: the `linkme` crate, MIT/Apache, distributed slice; prefer
  `build.rs` to avoid linker quirks on three OSes.)
- Advisory: `Behavior` at `core/src/circuit/component.rs:43` has `deny_unknown_fields`, which serde does not support together with `#[serde(flatten)]`. R1 must drop it and reject unknown keys in `PartType::parse` instead.
- Contract each part implements:

```rust
pub struct PartType {
    pub type_name: &'static str,                       // "diode"
    pub parse: fn(&toml::Table, &Component) -> Result<Box<dyn PartModel>, String>, // deny unknown keys here
}
pub trait PartModel: Send {
    fn inputs(&self) -> &'static [InputSpec];          // name, kind (Momentary|Toggle|Slider|Choice(n)), default
    fn merged_pins(&self) -> Vec<(usize, usize)> { vec![] }
    fn stamp(&self, nodes: &[usize], inp: &Inputs, o: &SolverOptions, out: &mut Vec<Element>);
    fn outputs(&self, nodes: &[usize], sol: &Solution, out: &mut Outputs); // name -> f64
    // Wave 2+ hooks, default no-ops:
    fn on_pin_edges(&mut self, _edges: &[PinEdge], _t: Cycles) {}   // K5
    fn advance(&mut self, _dt_ns: u64) {}                           // K4 transient
}
```

- Per-part state generalizes `pressed`/`position` to `Inputs: BTreeMap<String, f64>` (declared
  by `inputs()`); outputs generalize `led_brightness` to `Outputs: BTreeMap<String, f64>` in
  `CircuitState.part_outputs[id]` (e.g. `brightness`, `brightness_1`, `angle_deg`, `rpm`, `level`).
- Engine: replace `SetButton` and `SetPosition` by `SetInput { component_id, input, value }`
  (keep the old two as thin aliases until the UI migrates, then delete). Snapshot gains
  `part_outputs`. Tauri `set_input` passes (id, input, value) through. These are one-time edits.
- The existing four types (`resistor`, `led`, `pushbutton`, `potentiometer`, `jumper`) are
  migrated into `parts/*.rs` in the same PR with unchanged behavior; existing tests must pass
  unmodified. `custom` stays rejected.
- Tests: `core/tests/circuit_component.rs` stops hard-coding a count; it asserts that the loaded
  names equal the directory listing and that every part type named in any TOML is registered.

### 1.2 Desktop registry design (tasks R2, R3)

R2, Tauri list: extend the existing `desktop/src-tauri/build.rs` (it already exists for sidecar staging) so it scans `../../components/*/component.toml`, writes
`$OUT_DIR/components_gen.rs` with `pub const COMPONENT_TOMLS: &[&str] = &[include_str!(...), ...]`
(absolute paths), `rerun-if-changed=../../components`. `circuit_cmds.rs` does
`include!(...)`. The unit test compares `component_library()` names to the folder listing instead
of a hard-coded array. The `jumper` hide rule becomes a TOML field `hidden = true` in
`[component]` (optional, default false; core field added in R1). Browser mode already globs.

R3, UI art and interaction (implemented):

**How to add a part (UI side).** Create `desktop/ui/src/lib/parts/<id>.svelte`, where `<id>` is the
component name (or the behavior type, to share art between components). Nothing else is edited:
`registry.ts` finds it with `import.meta.glob('./*.svelte')`. Lookup: component name, behavior type,
then `Fallback.svelte` (labelled box plus pins; placeable, selectable, wireable). The contract is
`src/lib/parts/types.ts`:

- Default export (the component body): props `ArtProps = { def, pins, body, props, inputs, outputs, id, layer }`.
  Draw in the footprint frame (mm, pin 0 at the origin) inside the `body` box (`body.cx/cy/w/h`; art
  bounds, hit box and footprint are one box). Pin positions come from component data (`pins`); do not
  draw the leg dots, `PartArt` does. `inputs` are current input values (defaults filled in), `outputs`
  are simulation outputs (`brightness` 0..1 for LEDs, plus any named `part_outputs` entry such as `rpm`). No hard-coded chrome colours; part illustration
  colours are fine (see `artStyle.ts`).
- Optional `<script module>` export `part: PartMeta`:
  `icon` (lucide component for the palette; default is the category icon),
  `inputs: InputDef[]` = `{ name, label, min, max, default, gesture, step?, grab?: {r}, format? }`,
  `halo` (art also renders with `layer: 'halo'` behind the body, e.g. an LED glow),
  `body: { anchor: 'pins' | 'below', margin? }` (hit box placement; size is `[footprint]`).
- Gestures, run by the one generic engine in `Canvas.svelte` (`canvas/gestures.ts`):
  `drag-angle` (knob, dx - dy), `drag-linear` (slider, dx), `press` (momentary, running only),
  `toggle` and `step` (click, running only). `grab.r` limits the grab to a circle of that radius
  around the body centre; without it the whole body grabs. Every input is sent through the single path
  `sim.setInput(part, name, value)` -> `sim_set_part_input`. Drag, step and toggle inputs also get an
  inspector widget when the part is selected. `name` must match the core model's input name.
- A gesture outside this set is a one-time change to `gestures.ts` and `Canvas.svelte` (UI manager).
- Tests: `src/lib/parts/registry.test.ts` proves a dropped module registers with no other edit;
  per-part checks use the shared hitbox spec.

Output plumbing: the Tauri `sim-snapshot` carries `part_outputs: {part id: {name: f64}}` (parts without
outputs omitted), the sim store keeps it in `sim.partOutputs` (cleared on Stop and when nothing is loaded), and
`Canvas.svelte` gives each art `outputs = mergeOutputs(...)` (`sim/outputs.ts`): the part's entry plus `brightness`,
where the eased LED brightness wins when known. Art modules just read `outputs.<name>` (e.g. `outputs.rpm`); no
per-part workaround is needed. `PartArt` mirrors the object into `data-outputs` on the part group for tests.

Still planned (not part of R3): `framebuffer` and `audio` output channels in Wave 3 (K8).

### 1.3 Refactor tasks (Wave 0, before any component)

| Id | Task | Owns | Size | Model |
|----|------|------|------|-------|
| R1 | Core registry: `parts/` dir, `build.rs`, `PartType`/`PartModel`, migrate 4 types + jumper, `Inputs`/`Outputs`, `SetInput` in engine, tests unchanged, rewrite `docs/adding-a-component.md`, `hidden` field | `core/src/circuit/*`, `core/build.rs`, `engine/src/emulator.rs`, `docs/adding-a-component.md` | L | Sonnet, Full review |
| R2 | Tauri: extend the existing `build.rs` with a generated component list, test by folder listing, `core/tests/circuit_component.rs` count removal | `desktop/src-tauri/build.rs`, `circuit_cmds.rs` (list part only), that test | S | Haiku |
| R3 | UI registry: `parts/` dir, move 4 arts, `Fallback`, `registry.ts`, generic interaction in Canvas, delete `ICON` map, `set_input` plumbing in `api.ts`/`mock.ts`/`sim_cmds.rs` | `desktop/ui/src/lib/**`, `sim_cmds.rs` | M-L | Sonnet, Light |

R1 first (it fixes the `Inputs`/`Outputs` JSON contract: snapshot field `part_outputs: {id: {name: f64}}`,
command `set_input(id, input, value)`). R2 is independent. R3 starts when R1's contract is
written down in the R1 brief (it can run in parallel against the contract, mocked in `mock.ts`),
and merges after R1 and `fix/component-hitboxes`. Nothing in Waves 1+ starts before R1+R2+R3 merge.

### 1.4 Shared-file ownership that cannot be removed

| File | Rule |
|------|------|
| `core/src/circuit/solver.rs`, `circuit.rs` | Single owner: one "solver track" of sequential workers (K1, K2, K3, K4). No two solver tasks in parallel. Component workers do not edit these; they request a capability. |
| `engine/src/emulator.rs` pin and bus hooks (K5, K6) | Single owner per capability, sequential. |
| `Canvas.svelte` | New gesture or channel type: UI manager only. |
| `ROADMAP.md`, `docs/index.md`, this file | CEO only. |

## 2. Catalog of target components

Legend. Model: **E** electrical (solver), **B** behavior-level (logic or protocol on pins),
**E+B** both. Observable = what a sketch can see. Size S (1 TOML + small art + test), M (new
model or complex art), L (new capability or big art). Priority 1 (core to learning), 2, 3.
Capabilities (K) are defined in 2.9.

A single TOML-only part reuses an existing type. "props" are per-placed-part values shown in the
inspector (resistance, color, temperature), the mechanism `resistor@330ohm` already uses.

### 2.1 Passives

| id | Name | Pins | Model | Sketch observes | UI / art | Needs | Size | Pri | Wave |
|----|------|------|-------|-----------------|----------|-------|------|-----|------|
| `resistor` (existing) + E-series picker | Resistor values | a, b | E, props | divider voltages | value picker (E12/E24 list), bands (exists), SMD/high-power skin optional | none | S | 1 | 1 |
| `capacitor` | Ceramic capacitor | a, b | E, transient | RC charge time via analogRead or digitalRead threshold | small disc, value label | K4 | M | 1 | 2 |
| `capacitor-electrolytic` | Electrolytic capacitor | plus, minus | E, transient, polarity warn | same; reverse voltage flagged | can with stripe, polarity | K4 | S after `capacitor` | 1 | 2 |
| `inductor` | Inductor | a, b | E, transient | RL time constant | coil art | K4 | S after K4 | 3 | 2 |
| `diode` | Diode (1N4148/1N4007) | anode, cathode | E, piecewise-linear (vf 0.65-0.7, rs) | blocks reverse, 0.7 V drop | glass or black body, band at cathode | K1 | S | 1 | 1 |
| `diode-schottky` | Schottky (1N5819) | anode, cathode | E, vf 0.3 | lower drop | body with band | K1 | S | 2 | 1 |
| `diode-zener` | Zener (props: 3.3, 5.1, 9.1 V) | anode, cathode | E, forward + reverse knee at vz | clamps to vz | body with band, value label | K1 (reverse knee in `Diode`) | S | 2 | 1 |

### 2.2 Switches and buttons

| id | Name | Pins | Model | Observes | UI / art | Needs | Size | Pri | Wave |
|----|------|------|-------|----------|----------|-------|------|-----|------|
| `switch-slide` | SPDT slide switch | com, a, b | E, switch element, input position (0/1) | selects a or b | clickable lever | K1 (`Switch` element) | S | 1 | 1 |
| `switch-toggle` | SPST toggle | a, b | E, input on/off | open/closed | lever, click toggles | K1 | S | 1 | 1 |
| `switch-dip8` | 8-way DIP switch | 1a..8a, 1b..8b | E, 8 inputs | per-way closed | 8 sliders, click each | K1, multi-input (R1) | M | 2 | 1 |
| `switch-tilt` | Tilt switch | a, b | E, input on/off (UI: tilt button) | open/closed with bounce option | ball tube art | K1 | S | 3 | 1 |
| `pushbutton` (existing) | Pushbutton bounce | a1, a2, b1, b2 | E, bounce_ms (in TOML, unused) | chatter | existing art | K5 for timed bounce | S | 3 | 2 |

### 2.3 Sensors (input)

| id | Name | Pins | Model | Observes | UI / art | Needs | Size | Pri | Wave |
|----|------|------|-------|----------|----------|-------|------|-----|------|
| `ldr` | Photoresistor | a, b | E, R = f(light 0..1) log curve (e.g. 1k at bright, 1M dark) | divider voltage via analogRead | disc with squiggle, light slider | R1 inputs | S | 1 | 1 |
| `thermistor-ntc` | NTC 10k (B=3950) | a, b | E, R = f(temp C) beta equation | divider voltage | bead art, temp slider | R1 inputs | S | 1 | 1 |
| `tmp36` | TMP36 | vcc, out, gnd | E, `out` as Thevenin(0.5 V + 10 mV/C, ~50 ohm) powered only when vcc>=2.7 V | analogRead gives temperature | TO-92 art, temp slider | K1 (Thevenin to node) | S | 1 | 1 |
| `potentiometer` (existing) + `pot-slide`, `pot-trimmer`, props 1k..100k | Slide pot, trimmer | a, wiper, b | E (exists) | | slide art with linear drag; trimmer screw art | R1 `drag-linear` | S each | 1 | 1 |
| `hc-sr04` | Ultrasonic | vcc, trig, echo, gnd | B: trig rising pulse (>=10 us) schedules echo high for `2d/343 m/s` | `pulseIn(echo)` equals distance | box with two cans, distance slider (2-400 cm) | K5 timed pin drive | M | 1 | 2 |
| `pir` | PIR motion (HC-SR501) | vcc, out, gnd | B: output high for hold time after motion input | digitalRead | dome art, motion button | K5-lite (timer in engine) | S | 2 | 2 |
| `dht11`, `dht22` | Temp/humidity | vcc, data, nc, gnd | B: single-wire protocol: host pulls low >=18 ms, sensor replies 40 bits with 26-28 us / 70 us highs | DHT library returns values | box art, 2 sliders | K5 (edge timestamps + timed drive, microsecond precision) | L | 2 | 3 |
| `flame-sensor`, `sound-sensor` | Flame / sound module | vcc, gnd, do, ao | E+B: `ao` Thevenin from slider; `do` comparator vs threshold input | analog and digital | PCB module with LED | K1 Thevenin to node | S | 3 | 1 |
| `ir-receiver` | IR receiver (VS1838) | out, gnd, vcc | B: UI button sends NEC frame; `out` idles high, pulses low per mark | IRremote decodes | black dome, remote popup | K5 timed drive; NEC encoder | L | 3 | 3 |
| `joystick` | Analog joystick | vcc, vrx, vry, sw, gnd | E: two pots plus button | 2 analog, 1 digital | square pad, 2D drag | R3 gesture `drag-2d` (UI manager) | M | 2 | 1 |
| `keypad-4x4` | 4x4 matrix keypad | r1..r4, c1..c4 | E: 16 switches (R x C) | Keypad library scans | 16 pressable keys | K1 `Switch`; multi-input | M | 2 | 1 |
| `rotary-encoder` | KY-040 style encoder | clk, dt, sw, vcc, gnd | E: 2 switches + button; a UI step produces the quadrature sequence A,B with delays | encoder library counts | knob with `step` gesture | K5 timed input (sequence generator) | M | 2 | 2 |

### 2.4 Outputs

| id | Name | Pins | Model | Observes | UI / art | Needs | Size | Pri | Wave |
|----|------|------|-------|----------|----------|-------|------|-----|------|
| `led-rgb` | RGB LED (common cathode / anode props) | r, g, b, common | E: 3 diodes with per-channel vf (R 2.0, G/B 3.0) | PWM color | dome with mixed color from 3 brightness outputs | K1, outputs map | S | 1 | 1 |
| `led-bar10` | 10-segment LED bar | a1..a10, k1..k10 | E: 10 diodes | | 10 bars | K1 | S | 1 | 1 |
| `seven-segment` | 7-seg (common cathode/anode, 1 digit) | a-g, dp, com | E: 8 diodes | | digit art | K1 | S | 1 | 1 |
| `seven-segment-4digit` | 4-digit 7-seg | a-g, dp, d1-d4 | E: multiplexed; persistence from brightness easing | multiplex libs | 4 digits | K1 | M | 3 | 3 |
| `buzzer-active` | Active buzzer | plus, minus | E: ~100 ohm load, tone when V>2 V | | disc, sound waves when on | K8 audio channel (or visual only first) | S | 1 | 1 |
| `buzzer-passive` | Passive buzzer / piezo | plus, minus | E+B: measures pin toggle frequency (`tone()`) | tone | audio via WebAudio at measured frequency | K5 edge log; K8 audio | M | 1 | 3 |
| `motor-dc` | DC motor (3-6 V) | a, b | E: R_arm + speed output ~ V (back-EMF later) | current drawn; MCU pin overload warning | spinning shaft art | K1; K3 for flyback realism | S | 2 | 1 |
| `servo` | Hobby servo (SG90) | gnd, vcc, signal (lead order brown, red, orange) | B: measures high pulse width (1-2 ms, 20 ms period) on `signal` | `Servo` library changes angle | horn rotates, `angle_deg` output | K5 edge log | M | 1 | 2 |
| `relay` | Relay module / 5 V relay | coil+, coil-, com, no, nc | E: coil resistor 70 ohm; contact switch by coil current > pull-in; click hysteresis | switched circuit | relay box, LED | K1 `Switch` controlled by node current (iterate) | M | 2 | 1 |
| `lcd-hd44780-16x2` | 16x2 LCD (4-bit parallel) | vss, vdd, v0, rs, rw, e, d0-d7, a, k | B: decode E-falling edges; DDRAM, CGRAM, cursor | LiquidCrystal works | 16x2 char grid, backlight | K5 edge log, K8 framebuffer; font ROM (CC0 5x8 HD44780 font, check license) | L | 1 | 3 |
| `lcd-i2c-16x2` | 16x2 with PCF8574 backpack | gnd, vcc, sda, scl | B: I2C slave 0x27 -> same HD44780 core | LiquidCrystal_I2C | same | K6, reuses LCD core | M after LCD | 2 | 3 |
| `oled-ssd1306` | 128x64 I2C OLED | gnd, vcc, scl, sda | B: I2C slave 0x3C; command decoder, GDDRAM, horizontal/page addressing | Adafruit_SSD1306 works | canvas 128x64 | K6, K8 framebuffer | L | 1 | 3 |
| `neopixel` | WS2812 (single, strip N=8, ring 12 via props) | din, dout, vcc, gnd | B: decode 800 kHz bit stream by high-time (0.4 vs 0.8 us); latch on >50 us low; shift to dout | FastLED/Adafruit_NeoPixel output | colored LEDs | K5 cycle-stamped edges (16 MHz: 0.4 us = 6 cycles) | L | 1 | 3 |
| `matrix-8x8-max7219` | 8x8 LED matrix on MAX7219 | vcc, gnd, din, cs, clk | B: SPI slave (16-bit frames: decode, intensity, scan limit, shutdown, test) | LedControl works | 8x8 dots | K6 (SPI attach) | M | 2 | 3 |
| `matrix-8x8-raw` | bare 8x8 matrix | r1-r8, c1-c8 | E: 64 diodes | multiplex | | K1 | M | 3 | 3 |

### 2.5 ICs

| id | Name | Pins | Model | Observes | UI / art | Needs | Size | Pri | Wave |
|----|------|------|-------|----------|----------|-------|------|-----|------|
| `74hc595` | Shift register | ser, srclk, rclk, oe, srclr, qa..qh, qh', vcc, gnd | B: edge-triggered shift/latch; outputs as Thevenin (25 ohm, pin_out_ohm) at logic levels | `shiftOut` drives LEDs | DIP-16 art, labelled | K5 edges; output drivers via Thevenin | M | 1 | 2 |
| `74hc165` | Parallel-in shift | ... | B: load / shift | `shiftIn` | DIP-16 | K5 | M | 3 | 2 |
| `uln2003` | Darlington driver | in1-7, out1-7, com, gnd | E: input above ~1.4 V turns on sink with ~1 V drop to gnd, flyback clamp to com | drives motors/relay | DIP-16 | K1 controlled switch, K2 | S | 2 | 2 |
| `l293d` | H-bridge driver | en1,2, in1-4, out1-4, vs, vss, gnd | B/E: logic-controlled push-pull drivers as Thevenin (vs - 1.4 V / 1.4 V sat) | motor direction and PWM speed | DIP-16 | K1 (Thevenin to node), K2 (so vs supply works) | M | 2 | 2 |
| `transistor-npn` | NPN BJT (2N2222/BC547) | b, c, e | E: piecewise-linear (vbe 0.7, beta 100, vce_sat 0.2) | switch loads | TO-92 | K3 | M | 1 | 2 |
| `transistor-pnp` | PNP BJT (2N3906) | b, c, e | E: mirror | high-side switch | TO-92 | K3 | S after NPN | 2 | 2 |
| `mosfet-n` | N-MOSFET (2N7000/IRLZ44N logic-level) | g, d, s | E: threshold vth, rds_on, linear/sat region simplified | switch loads | TO-92/TO-220 | K3 | M (S after BJT) | 1 | 2 |
| `opamp` | Op-amp (LM358-style, single) | in+, in-, out, vcc, gnd | E: VCVS gain 1e5 clamped to rails (rail-to-rail option), output resistance | comparator, amplifier, buffer | DIP-8 | K3 dependent source | M | 3 | 2 |
| `ne555` | 555 timer | gnd, trig, out, rst, ctrl, thr, dis, vcc | E+B: two comparators, SR latch, discharge transistor, output driver | astable blink, PWM | DIP-8 | K3, K4 | L | 3 | 2 |
| `lm7805` | 5 V regulator | in, gnd, out | E: out = min(vin - 2 V dropout, 5 V), current limit | powers circuits from battery | TO-220 | K2, K3 | M | 2 | 2 |

### 2.6 Power and misc

| id | Name | Pins | Model | Observes | UI / art | Needs | Size | Pri | Wave |
|----|------|------|-------|----------|----------|-------|------|-----|------|
| `battery-9v`, `battery-aa-pack`, `coin-cell` | Battery (props: volts, internal ohm) | plus, minus | E: floating voltage source with series ohm | powers external circuit; floating ground reference | clip/pack art | K2 | M | 1 | 2 |

### 2.7 What is realistic in the existing solver (no new capability, or K1 only)

Only after R1 inputs/outputs: resistor values and E-series, LDR, NTC, slide pot, trimmer,
joystick, simple switches without K1 only if modeled as `Button` variants (slide, toggle, tilt
are `Button` with a latched input; DIP and keypad as many `Button`s). TMP36, flame-sensor and
sound-sensor need K1 only (part-owned Thevenin to a node, per their Needs cells), so they are
Wave 1 and start after K1 merges, not in this no-capability tier. That is the whole "TOML plus art" tier. Everything with diodes
beyond the LED uses K1: generalize `Element::Led` into `Element::Diode { vf, rs, vz: Option<f64> }` (same
piecewise-linear iteration, a reverse knee for zener). That is small and unlocks the largest
group (diodes, RGB, bar, 7-seg, matrix, buzzer active load).

### 2.8 Not realistic without new capability

Capacitor, inductor, 555 (K4, time domain). Battery (K2, floating source). Regulator (K2 and K3). BJT,
MOSFET, op-amp (K3, three-terminal and dependent sources). HC-SR04, DHT, IR, NeoPixel, servo,
passive buzzer, 74HC595/165, HD44780 (K5, edge timestamps and timed drive). OLED, MAX7219, I2C LCD
(K6, bus slave API). Displays and audio (K8, new UI output channels).

### 2.9 New core capabilities

| K | Capability | Touches | Size | Unlocks | Wave |
|---|-----------|---------|------|---------|------|
| K1 | `Element::Diode` (replaces `Led`, with zener knee), `Element::Switch` (state from input, optional current-controlled with hysteresis), part-owned `Thevenin` to a node | `solver.rs`, `circuit.rs`, `behavior.rs` | M | diode family, switches, RGB, bar, 7-seg, relay, TMP36, flame/sound, L293D outputs | 1 |
| K2 | Floating voltage source (extra MNA row/unknown); needs ground-reference rule and a "floating network" diagnostic | `solver.rs` | M | battery, 7805, L293D with real VS, ULN2003 | 2 |
| K3 | Three-terminal and dependent sources: BJT (piecewise), MOSFET (piecewise), VCVS with clamp; iteration state per element | `solver.rs` | L | transistors, op-amp, regulator internals, 555 comparators | 2 |
| K4 | Transient: companion models (backward Euler) for C and L, `Circuit::advance(dt)` called by engine from MCU cycle count, adaptive step (event driven plus max step e.g. 20 us when any C or L is present), cost gate (skip when none) | `solver.rs`, `circuit.rs`, `engine/src/emulator.rs` | L | capacitors, inductors, 555, RC filters | 2 |
| K5 | Pin edge log with cycle stamps (`PinBus` records `(pin, level, cycle)` for subscribed pins) and timed pin drive (`schedule_drive(pin, level, at_cycle)`), delivered to `PartModel::on_pin_edges`; must not slow the hot loop when no subscriber | `core/src/mcu/*` (pins), `circuit.rs` | L | HC-SR04, DHT, IR, NeoPixel, servo, buzzer passive, 74HC595/165, HD44780, encoder sequences | 2 |
| K6 | Bus slave API: I2C device (address, `write(bytes)`, `read() -> byte`), SPI device (`transfer(byte) -> byte`) attached through `McuHandles.twi/.spi`; circuit wiring decides attachment from nets (SDA/SCL to A4/A5 or 20/21) | `core/src/mcu`, `circuit.rs` | M | SSD1306, I2C LCD, MAX7219 | 3 |
| K7 | Generic `Inputs` and `Outputs` (part of R1) | | in R1 | all | 0 |
| K8 | UI output channels: `framebuffer` (bytes + w/h, rendered on a canvas in the art), `audio` (frequency/duty to WebAudio, mutable), engine snapshot throttling for large buffers (diff or 30 Hz) | `engine/src/view.rs`, `state.rs`, UI | M | LCD, OLED, matrix, buzzers | 3 |
| K9 | Mechanical outputs (`angle_deg`, `rpm`) are plain scalars via Outputs, no new capability | | none | servo, motor | - |

### K1 status (branch `feat/solver-k1`)

Done in core: `Element::Diode` (forward, off, zener breakdown), `Element::Switch` (input-fixed or
voltage-controlled with hysteresis), `Element::Source` (referenced to a node, optionally gated by a
supply voltage). `Element::Led` stays as is (identical results), so no existing part changed.
Parts added (TOML plus model, no UI art; they use the Fallback art): `diode` (fit vf 0.62 V, rs 8 ohm:
0.66 V at 5 mA, matches Shockley 1N4148), `diode-schottky` (0.3 V), `diode-zener` (5.1 V, vf 0.7),
`switch-toggle` (SPST), `switch-slide` (SPDT), `tmp36`. Oracles used: catalog values for the diode (13.0
mA, with vf 0.7 / 330 ohm in the solver tests), Schottky (14.2 mA), zener (5.1 V, 6.9 mA), TMP36
(0.75 V at 25 C, 0.5 V at 0 C, analogRead 153); the shipped diode uses the Shockley-fitted 0.62 V + 8 ohm,
so its part test expects 19.21 mA behind the default 220 ohm resistor. Not done (still K1 in the table,
needs a follow-up before the parts that use it): current-controlled switch (relay), a latching relay state
across solves, multi-input switches (DIP8, keypad), `flame-sensor`, `sound-sensor` (need a comparator
output, `Source` covers only their analog pin), RGB, bar and 7-segment (pure part work on `Led`/`Diode`).

### K2 status (branch `feat/solver-k2-batteries`)

Done: `Element::Battery` (floating Norton source between any two nets, island reference, overload flag
`CircuitState::overloaded_sources`; see circuit.md). Parts: `battery-9v`, `battery-2xaa`, `battery-4xaa`,
`battery-coin-cr2032` (type `battery`) and `power-supply` (type `power_supply`, input `voltage`), with UI art
`battery.svelte` and `power-supply.svelte`. Oracles: 9 V / 1.5 ohm into 1 kohm = 8.9865 mA; series 3 V + 1.5 V into
100 ohm = 44.8 mA; Millman 3 V/0.3 with 6 V/0.6 into 100 ohm = 3.992 V; 9 V divider 2k/1k reads 2.9985 V on A0.
Existing parts unchanged (1000 random circuits, identical on main and branch). Not done: current limit on the
supply, battery discharge or capacity, polarity-reversed protection, regulator and L293D/ULN2003 follow-ups
(they can now use `Battery` for a real VS rail).

### K3 status (branch `feat/solver-k3-active`)

Done: `Element::Bjt`, `Element::Mosfet`, `Element::OpAmp`, `Element::Regulator` (models and convergence rules in
circuit.md). Parts: `npn-2n2222`, `npn-bc547`, `pnp-2n3906` (type `bjt`), `mosfet-n-2n7000`, `mosfet-n-irlz44n`,
`mosfet-p-irf9540` (type `mosfet`), `opamp-lm358` (type `opamp`, dual, DIP-8), `lm7805` (type `regulator`), with
UI art `bjt`, `mosfet`, `mosfet-n-2n7000`, `opamp`, `regulator` (TO-92, TO-220, DIP-8 packages, shared geometry in
`to-package.ts`). Category `active` (the palette labels it Active). Oracles: NPN driver Ic = (5 - 2 - 0.2) / 222 = 12.61 mA
saturated; active Ic = beta x Ib = 1.388 mA from 470k; PNP high side 12.61 mA; IRLZ44N from D8 13.57 mA at Rds(on)
0.022 ohm; 2N7000 at 3.3 V gate and IRF9540 on the load line of the level-1 equations; follower 2.5 V, x3 amplifier
3.000 V, comparator 3.5 V / 0.02 V; LM7805 from 9 V into 100 ohm 4.995 V / 49.95 mA (battery 54.95 mA), from 6 V about
3.97 V, 12 V into 10 ohm 495 mA, into 3 ohm limited to 1 A / 3 V. Existing parts unchanged (1000 random pre-K3
circuits, identical f64 bits on main and branch; `circuit_k3_equiv.rs` keeps the golden hash). Datasheet numbers are
UNVERIFIED (one source each). Not done: relay and transistor-driven coils, Darlington part, MOSFET body diode,
Early effect, 555 comparators (K4), op-amp offset and slew.

## 3. Waves

Rule: a wave starts when its prerequisites are merged. Inside a wave, tasks that do not share a
file run in parallel. After Wave 0 no component task edits a shared file, so component tasks never
conflict with each other; only capability tasks (K) are serialized per owner (1.4).

### Wave 0: foundation (serial gate, ~3 tasks)
R1, R2, R3 (1.3) plus branch `fix/component-hitboxes` (already running). Gate for everything.
Order: R1 and R2 parallel; R3 against R1's contract; then a smoke test: existing 4 parts
unchanged, blink e2e still passes.

### Wave 1: no new core capability beyond K1 (about 20 tasks, almost all Haiku)
- Solver track (sequential, one worker): **K1** first (Sonnet, Full review: solver is critical logic).
- After R1-R3, parallel immediately (TOML + art + test, no K): `ldr`, `thermistor-ntc`,
  `pot-slide`, `pot-trimmer`, resistor E-series picker, `joystick`
  (needs `drag-2d` gesture, UI manager first).
- After K1 merges, parallel: `tmp36`, `flame-sensor`, `sound-sensor` (Thevenin to node, K1),
  `diode`, `diode-schottky`, `diode-zener`, `switch-slide`,
  `switch-toggle`, `switch-dip8`, `switch-tilt`, `keypad-4x4`, `led-rgb`, `led-bar10`,
  `seven-segment`, `buzzer-active` (visual only, audio later), `motor-dc`, `relay`.
- Wave 1 headline value: students get diodes, switches, RGB, 7-seg, bar graph, sensors.

### Wave 2: new capabilities, two independent tracks
- **Track A, solver (strictly sequential, one owner):** K2 -> K3 -> K4. Components follow each:
  after K2: `battery-*`; after K3: `transistor-npn`, `transistor-pnp`, `mosfet-n`,
  `opamp`, `lm7805` (needs K2 and K3); after K4: `capacitor`, `capacitor-electrolytic`, `inductor`, `ne555`. Component tasks
  of a finished K run in parallel while the next K is built (they only add new files).
- **Track B, MCU edges (sequential K5 then parallel components):** K5, then `servo`,
  `74hc595`, `74hc165`, `hc-sr04`, `pir`, `rotary-encoder`, `pushbutton` (K5 timed bounce). `l293d` and `uln2003` also depend on
  Track A's K2 (tracks are not independent for these two), so they start only after K2 merges.
- Tracks A and B share no files (`solver.rs`/`circuit.rs` solver parts vs `core/src/mcu/pins`);
  `circuit.rs` is touched by both, so K5 limits its `circuit.rs` edit to the subscription
  plumbing and is sequenced after K4's merge OR assigned to the same manager.

### Wave 3: protocols and displays
- **K6 and K8** (parallel with each other, different files), then: `oled-ssd1306`,
  `matrix-8x8-max7219`, in parallel.
- Needs K5 only: `neopixel`, `dht11`, `dht22`.
- Needs K5 and K8: `lcd-hd44780-16x2`, `lcd-i2c-16x2` (after `lcd-hd44780-16x2` merges), `ir-receiver`,
  `buzzer-passive` (after K8 audio, moved here from Wave 2).
- Remaining: `seven-segment-4digit`, `matrix-8x8-raw`.

Dependency summary:

```
R1,R2,R3,(fix/component-hitboxes) -> Wave 1 TOML parts
R1 -> K1 -> diode/switch/RGB/bar/7seg/relay/...
K1 -> K2 -> K3 -> K4      (solver owner, serial)
K2 -> battery, l293d, uln2003 ; K3 -> BJT, MOSFET, op-amp, 7805 ; K4 -> C, L, 555
R1 -> K5 -> servo, 595, 165, HC-SR04, DHT, IR, NeoPixel, HD44780, encoder
R1 -> K6 -> SSD1306, MAX7219, LCD-I2C        K8 (UI channels) -> LCD, OLED, matrix, buzzer audio
```

Review sizing (per project rules): Full for K1-K6 (solver, timing, bus protocol), the 74HC595,
L293D, servo, NeoPixel, DHT, HD44780, SSD1306 models (protocol correctness); Light for TOML plus
art parts and for data entry that already has two sources.

Data rule: component values (Vf, beta, thermistor B, sensor timing) need two independent
sources (datasheet plus a second); mark unverified values in the TOML `description`, per the
project's gotchas. Fonts or art from third parties must be CC0 or compatible with GPL-3.0 (app)
and recorded in `NOTICE-art.md`; `core` models stay MIT/Apache with no GPL dependency.

## 4. Per-component acceptance template

Copy into the worker brief. A component is done when all boxes hold.

- [ ] Only new files added (1. checklist). No edit to a shared file (if needed, stop and report).
- [ ] `component.toml` loads; pins on the 2.54 mm grid where the real part is breadboard-friendly; pin names match the real datasheet; `description` first sentence is a short hint and names the source of values.
- [ ] Core test `core/tests/part_<id>.rs` has at least: (a) one known-answer solve with tolerance (section 5), (b) one degenerate input (floating pin, unpowered, zero or max prop value) that does not panic or produce NaN, (c) input and output names declared, (d) for K5/K6 parts a protocol replay with the exact bytes or edge times.
- [ ] If the part has a limit (current, polarity, voltage), exceeding it produces a diagnostic, not silent nonsense.
- [ ] Art: a module in `parts/` (or a TOML-only part using the fallback, accepted only for Priority 3). Pins drawn at pin coordinates; rotation by quarter turns keeps legs at the pin dots; dark and light theme both readable.
- [ ] Art review at zoom: `npm run shots`, then inspect the screenshot at 100%, 400% and at the maximum canvas zoom for a hole-aligned placement. Check: no clipped shapes, labels readable at min zoom, polarity marks, lit/active state visible, no overlap with neighbouring hole rows, legs touch the hole centers.
- [ ] Hitbox and placement: register the id with the generic per-component spec from branch `fix/component-hitboxes` (do not copy its logic): hitbox covers the art, pin hover targets match the holes, drag and rotate keep the part selected.
  The generic spec needs no edit per part: it tests every rotation the app can place (decided by real placement, cross-checked against a grid oracle) and asserts the app refuses the rest with "no room to rotate" and the part unchanged.
  Pin hover is checked from the real pin positions: on a pin hits it, 9 px and radius+1 px out hit the nearest pin within the radius or nothing. Never add per-part skips or timeouts; if it fails, fix the part.
- [ ] Interaction: every declared input reachable from the canvas or inspector, keyboard operable; the gesture is the generic one from R3.
- [ ] `cargo test --workspace`, `cargo clippy --workspace -- -D warnings`, `cargo fmt --check`, `cd desktop/ui && npm test` pass; output pasted in the PR.
- [ ] For parts the blink-style e2e can exercise: add an `core/tests/e2e_<id>.rs` only when a sketch hex exists in `firmware/` (keep to Priority 1 parts; use the existing hex pipeline, do not require the Arduino IDE).
- [ ] PR body: what, values and sources, how tested, screenshot paths.

Wave gates add one batch smoke test (CEO): full `cargo test --workspace` on `main`, and blink on
Uno and Mega.

## 5. Verification oracles (known-answer circuits)

Use closed-form results with stated tolerance (default 1 percent unless noted). Every solver
oracle also runs in a Uno and a Mega variant where an MCU pin is involved (pin out resistance 25 ohm).

| Part | Circuit | Expected |
|------|---------|----------|
| Resistor E-series | 5 V, 10k + 10k divider | mid = 2.500 V |
| LDR | 5 V - 10k - node - LDR - GND, LDR at bright (1k) and dark (1M) | node = 0.4545 V and 4.95 V; analogRead 93 and 1013 +-2 |
| NTC 10k B3950 | 5 V - 10k - NTC - GND at 25 C, 0 C, 50 C | R = 10k, 33.62k, 3.59k; node 2.50, 3.85, 1.32 V (+-2 percent, beta equation) |
| TMP36 | out at 25 C | 0.750 V; 0 C = 0.500 V; analogRead(0.75 V) = 153 +-1 |
| Slide pot / trimmer | pot at 0.25 across 5 V | wiper 1.25 V |
| Diode | 5 V - 330 - diode (vf 0.7) - GND; reversed | I = 13.0 mA; reversed < 1 nA |
| Schottky | same, vf 0.3 | I = 14.2 mA |
| Zener 5.1 V | 12 V - 1k - zener (reverse) - GND | node = 5.1 V, I = 6.9 mA |
| Switch / DIP / keypad | pull-up pin reads HIGH open, LOW closed; keypad scan: only pressed key's row/col pair connects | exact logic |
| RGB / bar / 7-seg | each segment 5 V - 220 - segment: brightness equals LED brightness for the same current as the single `led` oracle (3.0 V Vf: I = 9.1 mA) | equal to existing LED test |
| Relay | coil 5 V across 70 ohm, contact in series with LED | contact closed when coil I > pull-in, opens below drop-out (hysteresis); LED lights |
| Buzzer active | across 5 V via pin | `on` output = 1 when V > 2 V |
| Motor | 5 V across 20 ohm armature | I = 250 mA, flags overload on MCU pin (> 40 mA) |
| Battery 9 V | 9 V - 900 ohm - GND | I = 10 mA; floating (no ground path) reports floating-net diagnostic |
| 7805 | in 9 V, load 100 ohm | out = 5.00 V, I = 50 mA; in 6 V gives out = 4.0 V (dropout) |
| NPN | 5 V - 1k - LED - C; base 5 V - 10k - B; E GND | Ib = (5 - 0.7)/10k = 430 uA, saturates; Vce <= 0.2 V; I(LED) matches resistor-limited value; base low gives I < 1 uA |
| MOSFET | gate 5 V (logic level), drain load 100 ohm from 5 V | Vds = Rds_on x I, small; gate 0 V: off |
| Op-amp | follower with 2 V input; non-inverting x2 with 1k/1k | out = 2.00 V; 4.00 V (clamped under rail) |
| Capacitor (K4) | 5 V - 10k - 100 uF - GND from t = 0 | v(t) = 5(1 - e^{-t/1 s}); at 1 s = 3.161 V, at 5 s = 4.966 V (+-1 percent); with the digital pin reading LOW to HIGH at 2.5 V crossing t = 0.693 s |
| Inductor | 5 V - 100 ohm - 1 H | i(t) = 50 mA(1 - e^{-t/10 ms}) |
| 555 astable | R1 1k, R2 10k, C 10 uF | f = 1.44 / ((R1 + 2R2) C) = 6.86 Hz +-3 percent; duty = (R1+R2)/(R1+2R2) = 52.4 percent |
| HC-SR04 | distance 100 cm, sketch with `pulseIn(echo)` | 5831 us +-20 us (2d / 343 m/s) |
| Servo | `Servo.write(0/90/180)` | high pulse 544/1472/2400 us (library defaults) maps to 0/90/180 deg +-2 deg |
| 74HC595 | shift `0b10110010` MSB first, latch | qa..qh = pattern; qh' outputs oldest bit after 8 more clocks; `oe` high tri-states |
| 74HC165 | parallel load pattern, shift in | read byte equals pattern |
| ULN2003 | in high with load to 5 V | out sinks, low side < 1.2 V at 100 mA |
| L293D | en high, in1 high, in2 low | out1 = vs - 1.4 V, out2 = 0.2 V; swap reverses; en low: both off |
| HD44780 | the exact init sequence of LiquidCrystal `begin(16,2)` plus `print("Hello")` replayed as edge times | DDRAM row 0 = "Hello"; also cursor/clear/shift commands |
| SSD1306 | init bytes from Adafruit_SSD1306 plus a known framebuffer write | decoded framebuffer equals the written image; known pixel set, CRC match |
| MAX7219 | SPI frames: decode mode off, intensity, scan limit 7, row 1 = 0xAA | 8x8 row 1 = 10101010 |
| NeoPixel | stream of `GRB` for 8 LEDs from known colors at 800 kHz with 16 MHz cycle edges | decoded colors equal; reset gap latches; din to dout passes the remaining pixels |
| DHT11/22 | replay of a known 40-bit frame (e.g. 55 percent, 24 C) | DHT library checksum passes; values returned |
| IR receiver | NEC frame for a known code | IRremote decodes address and command |
| Rotary encoder | one detent clockwise then counterclockwise | quadrature sequence 00,01,11,10 and reverse; library count +1 / -1 |
| PIR | motion input, hold 3 s | out high for hold time, then low, with block time |
| Joystick | center, max | analogRead 512 +-2, 0 and 1023 |
| Diagnostics | LED polarity reversed, electrolytic reversed, over-current on a pin, floating net, battery shorted | each yields the specific diagnostic |

External cross-check (oracle only, never code to copy): simulate the same netlist in an
independent tool (a quick `ngspice` run or hand calculation recorded in the test comment) and
compare to the table; for protocol parts, use the real Arduino library sources compiled to a
`.hex` in `firmware/` and run on the emulated MCU.

## 6. Open questions for the shareholder

1. Priority between breadth (Wave 1: roughly 20 simple parts, quick) and depth (K4 transients for capacitors, 555, which is a large solver investment). Proposal: do both tracks in parallel.
2. Are displays (OLED, LCD, NeoPixel) required in the first release of "more components", or is Wave 1 plus Track A acceptable first?
3. Realism level for K3: piecewise-linear BJT/MOSFET (proposed, fast, learner-friendly) versus full Ebers-Moll/Shichman-Hodges (slower, needs better solver convergence).
4. Audio output for buzzers: acceptable to play sound from the app (WebAudio, mutable by default)?
5. Third-party art and fonts (HD44780 font ROM, Fritzing-style part images): allowed only if CC0 or GPL-3.0 compatible; confirm that Pinboard draws its own SVG parts.
6. Sensor datasheet values need two sources each; confirm that "typical" values are acceptable where manufacturers disagree (DHT timing, thermistor B).

## K5 status
Done (branch `feat/k5-timing-parts`): timed run loop (`core/src/circuit/timed.rs`, docs/circuit.md "K5"), parts `servo`,
`74hc595`, `hc-sr04`, `rotary-encoder`, `pushbutton` bounce (opt-in). Tests: `core/tests/part_k5.rs`,
`core/tests/k5_equivalence.rs` (exact f64 bits of 1000 random old-part circuits, main vs branch: identical),
`engine/tests/k5_perf.rs`, UI `desktop/ui/tests/parts-timed.spec.ts`.
Not done: `74hc165` (needs a load input and parallel pins, same pattern), `pir`, `dht11/22`, `ir-receiver`, `neopixel`,
`lcd-hd44780` (need K5 plus K6/K8); the scope does not show part-driven net edges at cycle resolution; no sketch
(pulseIn, Servo, shiftOut) was run end to end because the hex fixtures do not include them.
Servo pulse mapping differs from the plan text (1.0 ms = 0 deg): it follows the Arduino `Servo` library 544..2400 us.
