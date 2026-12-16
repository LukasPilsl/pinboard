# Pinboard documentation

Pinboard — a circuit simulator for Arduino boards. Not affiliated with Arduino.

Start with [the README](../README.md) for what Pinboard is and how to run it. This page lists the
technical documentation by topic. Files marked **legacy** describe the earlier egui app, which the Tauri UI replaced.
They are kept for their design and engine notes.

## Contributing

- [CONTRIBUTING.md](../CONTRIBUTING.md): repository layout, build and test commands, testing
  approach, license rules and pull request conventions.
- [adding-a-component.md](adding-a-component.md): step-by-step guide to adding a part, with a worked
  example (`docs/examples/example-blue-led/`).
- [ROADMAP.md](../ROADMAP.md): the phases, the open questions and the decisions taken so far.
- [release.md](release.md): building installers and the release workflow.
- [publishing.md](publishing.md): the step-by-step checklist for the first public release.
- [legal-audit.md](legal-audit.md): licence and trademark audit with its resolution log (engineering review, not legal advice).

## Hardware model (`core`)

- [cpu-architecture.md](cpu-architecture.md): the AVR CPU module, its layout, and how instructions
  are tested against avr8js.
- [peripherals.md](peripherals.md): the peripheral framework, how a peripheral plugs into the CPU,
  and how to add one.
- [emulator-performance.md](emulator-performance.md): benchmarks and the changes that made the
  emulator faster.
- [board-format.md](board-format.md): `boards/<name>/board.toml`, the board definition format and the
  rule for verified values.

## Circuits

- [breadboard.md](breadboard.md): the breadboard model: presets, connectivity, geometry, and several
  breadboards on one circuit.
- [circuit.md](circuit.md): the netlist and DC solver, and how the circuit is coupled to the CPU's
  pins.
- [component-format.md](component-format.md): `components/<name>/component.toml`, its sections,
  behaviors and validation rules.
- [adding-a-component.md](adding-a-component.md): how to add a part, including the palette list in
  the desktop app.

## Desktop app

- [desktop-ui.md](desktop-ui.md): the Tauri UI: canvas, parts, wires, Program mode, project flows,
  live simulation, and the real-window self-test. Start here for the current app.
- [desktop-backend.md](desktop-backend.md): Tauri commands and events, and how they map to the
  backend state.
- [project-format.md](project-format.md): the project folder layout and the `<Name>.pinboard` file.
- [toolchain.md](toolchain.md): compiling sketches with `arduino-cli`: how it is located, what
  Pinboard passes to it, and how diagnostics are shown. Its code paths still say `app/src/toolchain`;
  the module now lives in `engine/src/toolchain`. The Program mode section describes the legacy UI.
- [ui-design.md](ui-design.md) **(legacy)**: the egui design tokens and layout. The Tauri UI has its
  own theme tokens in `desktop/ui/src/styles/`.
- [app-architecture.md](app-architecture.md) **(legacy)**: the egui app and its threads. The emulator
  thread and command model it describes still apply; the `engine/` crate now holds that logic.

## Serial ports (Phases 5 and 6)

- [serial-ports-research.md](serial-ports-research.md): which virtual-port approaches the Arduino
  tooling can detect on macOS, Linux and Windows, with measured and unverified results marked.
- [serial-ports-prototype.md](serial-ports-prototype.md): the `discovery/` prototype, what was
  verified with `arduino-cli`, and what is not yet tested.

## Other

- [../NOTICE-art.md](../NOTICE-art.md): attribution and license for the board art derived from
  Arduino's design files.
- [../firmware/README.md](../firmware/README.md): the example sketches, how the `.hex` files are
  built, and which tests use them.
