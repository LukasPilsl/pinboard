<p align="center"><img src="assets/logo/logo-horizontal.svg" alt="Pinboard" width="360"></p>

# Pinboard

**Pinboard — a circuit simulator for Arduino boards.** Independent open-source project, not affiliated with Arduino.

Pinboard is an open-source desktop circuit simulator for learning and professional use.
Pick a board, build a circuit on a breadboard, and run a sketch on a simulated
ATmega328P (Arduino Uno) or ATmega2560 (Arduino Mega 2560). The CPU, timers and serial
port are emulated in Rust; the app is built for Windows, macOS and Linux (see Status for what has been run).

> **Status: pre-release, unsigned builds, Windows virtual serial port not available.**
> The simulator, breadboard builder and in-app programming work. Connecting the
> official Arduino IDE to the virtual board is not finished yet. The virtual serial port is
> available on macOS; Linux is implemented but not run (see [docs/serial-ports.md](docs/serial-ports.md)).
> Builds are not code-signed. See [Status](#status)
> and [Install](#install).

## Features

**Boards**
- Arduino Uno (ATmega328P) and Arduino Mega 2560 (ATmega2560).
- Board drawings are vector art derived from Arduino's official design files
  (see [Licenses and attribution](#licenses-and-attribution)).

**Build mode**
- Breadboards in several sizes (830, 400 and 170 tie points, split-rail option);
  place more than one and move, rotate, duplicate and delete them.
- Parts: LED, resistor, pushbutton. Parts are defined as folders in `components/`.
- Dupont-style wires that route only horizontally and vertically, with waypoints.
- Shorts and parts whose legs share a strip are reported before you run.
- Undo and redo, component search (Cmd/Ctrl+K), and a Check button.
- Live simulation: Run, Stop and Reset, a speed control from 0.01x to 10x, LED
  brightness that follows the simulated current, and pin levels in tooltips.
  The status bar shows the speed the emulator actually reaches, which can be lower
  than the requested speed on slower machines.
- Starter templates: Blink, Analog read, Millis and PWM, Serial hello. You can also
  load any `.hex` file.

**Program mode** (an Arduino IDE 2.x style editor)
- Monaco code editor with `.ino`, `.c`, `.h` and `.cpp` files.
- Verify compiles the sketch with `arduino-cli`; problems link to their editor line.
- Upload loads the compiled program into the simulated board.
- Output panel, Serial Monitor and Serial Plotter for the simulated board's serial port.
- Program mode is opt-in per project. A switch in the top bar turns it off again, so
  other tools can use the virtual board's serial port.

**Projects** are folders, like a VS Code workspace:

```
Blink/
  Blink.pinboard     project file (JSON: name, controller, simulation settings)
  schematic.json     the Build-mode circuit
  Blink.ino          your sketch (and any .c, .h or .cpp files)
```

## Two ways to program the virtual board

1. **Build the circuit, then use the official Arduino IDE.** This is the intended
   workflow: Pinboard shows the board and circuit while Arduino IDE 2.x uploads a
   sketch through a virtual serial port. **Available on macOS; Linux is implemented but
   not run, and Windows is not yet supported** (it needs a virtual COM port pair driver).
   Installing the connection is one click in the app; setup is in
   [docs/serial-ports.md](docs/serial-ports.md). Upload and the serial monitor have been
   exercised with the IDE's own `arduino-cli` on macOS; a first run in the Arduino IDE 2.x
   window itself is still to be confirmed by hand. By default the virtual
   port carries no USB identifiers, so you pick Arduino Uno or Mega once under
   Tools > Board. An opt-in setting, "Identify as an Arduino Uno/Mega" (off by default),
   makes the port use Arduino's USB identifiers for compatibility only so the IDE
   auto-selects the board; Pinboard is not affiliated with Arduino.
2. **Program inside Pinboard.** Edit, verify and upload in Program mode, then
   watch the circuit and serial output in Build mode. **Available now.**

## Requirements

- [Node.js](https://nodejs.org/) (LTS) and npm, for the desktop UI.
- [Rust](https://rustup.rs/) (stable), for the emulator and the Tauri backend.
- The [Tauri 2 prerequisites](https://v2.tauri.app/start/prerequisites/) for your
  operating system.
- For Verify and Upload in Program mode: `arduino-cli` with the `arduino:avr` core.
  Pinboard finds `arduino-cli` through the `PINBOARD_ARDUINO_CLI` environment variable,
  your `PATH`, or the copy bundled with Arduino IDE 2.x.
  Pinboard does not install `arduino-cli` or the core, and it does not use the network
  for them. If the core is missing, Program mode explains how to install it.

Build mode and simulation need no external tools.

## Install

Pre-release builds are attached to the
[GitHub releases](https://github.com/lukaspilsl/pinboard/releases) of this repository. They are
**not code-signed** yet, so each OS asks for a one-time confirmation on first launch. Check the
download against `SHA256SUMS` from the same release. More detail: [docs/release.md](docs/release.md).

**macOS** (`Pinboard_<version>_aarch64.dmg` for Apple silicon, `_x64.dmg` for Intel, `_universal.dmg` for both):
open the dmg and drag Pinboard to Applications. On first launch right-click the app, choose
**Open**, then **Open** again. If macOS still refuses ("is damaged" or "cannot be verified"), remove the
quarantine flag and open it again:

```sh
xattr -dr com.apple.quarantine /Applications/Pinboard.app
```

**Windows** (`Pinboard_<version>_x64-setup.exe`): run the installer. If SmartScreen shows
"Windows protected your PC", click **More info**, then **Run anyway**. Pinboard needs the Microsoft
Edge WebView2 runtime (already part of Windows 11 and current Windows 10; the installer downloads it
if missing). Connecting the Arduino IDE needs a virtual COM port pair driver, see
[docs/serial-ports-research.md](docs/serial-ports-research.md).

**Linux** (x86_64 and aarch64):

```sh
sudo apt install ./pinboard_*.deb          # Debian, Ubuntu and derivatives
chmod +x Pinboard_*.AppImage && ./Pinboard_*.AppImage   # any distribution
```

### Build from source

Needs Rust 1.94 or newer, Node.js 20 or newer, and the
[Tauri 2 prerequisites](https://v2.tauri.app/start/prerequisites/) for your OS (on Linux:
`libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev libayatana-appindicator3-dev patchelf`).

```sh
cd desktop/ui
npm ci
npm run tauri:build     # installers for your OS in target/release/bundle/
```

### Run from source

```sh
cd desktop/ui
npm install
npm run tauri dev
```

This starts the Vite dev server and the Tauri window with hot reload.
Run the Rust tests from the repository root (see [CONTRIBUTING.md](CONTRIBUTING.md)).

## Repository layout

| Path | Contents |
|------|----------|
| `core/` | Emulator core (`pinboard-core`): CPU, peripherals, board data, breadboard and DC solver. No GUI dependencies. |
| `engine/` | Simulation engine (`pinboard-engine`): emulator thread, project folders, placement, toolchain. |
| `desktop/src-tauri/` | Tauri 2 backend (`pinboard-desktop`): commands that connect the UI to the engine. |
| `desktop/ui/` | Desktop UI: Svelte 5, TypeScript and Monaco. |
| `discovery/` | Prototype of the Arduino pluggable-discovery tool for virtual serial ports. |
| `tools/` | Board art generator (`board-art`), avr8js oracle generator for CPU tests, notes for the discovery tool. |
| `boards/` | Board definitions (`board.toml`) and board art (`art.json`). |
| `components/` | Component definitions (`component.toml`), one folder per part. |
| `firmware/` | Example sketches and the compiled `.hex` files the tests and templates use. |

## Documentation

- [docs/index.md](docs/index.md): all technical documentation.
- [docs/adding-a-component.md](docs/adding-a-component.md): add a new part.
- [CONTRIBUTING.md](CONTRIBUTING.md): build, test and contribute.
- [ROADMAP.md](ROADMAP.md): the plan, the phases and the open questions.

## Status

| Area | State |
|------|-------|
| Board data (Uno, Mega 2560) | Done. Values with fewer than two sources are marked `unverified`. |
| CPU core and peripherals (GPIO, timers, USART, ADC, PWM) | Done, tested against avr8js and against compiled firmware. I2C and SPI registers exist, but they do not drive pins yet. |
| Breadboard, parts, wires, DC solver | Done. |
| Desktop app: start screen, projects, Build mode, live simulation | Done. |
| Program mode: editor, Verify, Upload to the virtual board, serial monitor and plotter | Done. |
| Virtual serial port for the official Arduino IDE | Available on macOS (checked with `arduino-cli`; the IDE window itself is untested). Linux is implemented but not run (see [docs/serial-ports.md](docs/serial-ports.md)). Not available on Windows. |
| IDE upload over the virtual port | Implemented on macOS and Linux (STK500 bootloader protocol); run on macOS only. |
| Installers | Unsigned pre-release builds from CI. Code signing and notarization: not done. |

## Privacy

Pinboard collects no data. The only network request it makes is an optional update check: a
single GET to `api.github.com` (the public releases list of this repository) a few seconds after
start, with no account, cookies or identifiers. Turn it off under About, "Check for updates on
startup".

## Licenses and attribution

- **`core/`** (`pinboard-core`): MIT OR Apache-2.0. See `core/LICENSE-MIT` and `core/LICENSE-APACHE`.
- **Desktop app, engine and discovery tool**: GPL-3.0-only.
- **Board art** (`boards/*/art.json` and the SVG previews): derived from the Arduino
  Uno Rev3 and Mega 2560 Rev3 design files, licensed CC BY-SA 4.0 by Arduino. Details
  are in [NOTICE-art.md](NOTICE-art.md).
- **`arduino-cli`** is GPL-3.0. Pinboard runs it as a separate program and does not
  bundle or link it.
- Pinboard is an independent project. It is not affiliated with, endorsed by or sponsored by
  Arduino. Arduino and the Arduino logo are trademarks of Arduino; they are named here only to
  say which boards Pinboard simulates.
- Full texts: [LICENSE](LICENSE) (GPL-3.0), [LICENSE-MIT](LICENSE-MIT), [LICENSE-APACHE](LICENSE-APACHE).
  Bundled firmware: [licenses/LGPL-2.1.txt](licenses/LGPL-2.1.txt), [licenses/avr-libc-LICENSE.txt](licenses/avr-libc-LICENSE.txt).
  Dependencies: [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md). Overview: [NOTICE](NOTICE).
  Engineering licence and trademark audit with its resolution log (not legal advice): [docs/legal-audit.md](docs/legal-audit.md).
- **AI assistance:** much of this code was written with Claude (Anthropic) under human direction;
  commits carry `Co-Authored-By` trailers.

Contributions to `core/` must not add GPL dependencies. See [CONTRIBUTING.md](CONTRIBUTING.md).
