# Firmware fixtures

Real compiled programs used as test input for the `core` CPU emulator.

- `blink/blink.ino`: Phase 1 blink. No Timer0, Serial or `delay()`. Toggles D13 (PB5 on the Uno, PB7 on the Mega) through `PINB`, with one `_delay_ms(1)` per loop.
- `blink_classic/blink_classic.ino`: the classic Arduino Blink (`digitalWrite` + `delay(1000)`, LED on for 1 s, off for 1 s). It uses Timer0 and is the Blink template the desktop app loads (`out/blink_classic_*.hex`). Keep the Phase 1 `blink` for the raw-timing tests; at 1x its 1 ms toggle only averages to half brightness.
- `serial_hello/`, `millis_pwm/`, `adc_read/`: Phase 2 sketches (Serial, analogWrite and millis, analogRead), read by `core/tests/e2e_firmware.rs`. Hex files are `out/<sketch>_uno.hex` and `out/<sketch>_mega2560.hex`; `scripts/build-firmware.sh` builds every sketch.
- `out/blink_uno.hex`, `out/blink_mega2560.hex`: the committed build outputs, read by `core/tests/cpu_blink_hex.rs` with `include_str!`.
- The desktop app lists `out/*_uno.hex` / `out/*_mega2560.hex` in its Examples menu (label = file name without the board suffix), so a new sketch built by `scripts/build-firmware.sh` shows up automatically.

## Provenance

Each hex file is built from the sketch of the same name in this directory (`<sketch>/<sketch>.ino`,
Pinboard's own trivial test sketches) for the Uno (`arduino:avr:uno`, `_uno.hex`) and the Mega 2560
(`arduino:avr:mega`, `_mega2560.hex`). Sketches: `blink`, `blink_classic`, `serial_hello`, `serial_echo`,
`millis_pwm`, `adc_read` (6 sketches x 2 boards = 12 files).

| Tool | Version |
|---|---|
| arduino-cli | 1.2.0 (bundled with Arduino IDE 2.x) for the committed files |
| Arduino AVR core (`arduino:avr`) | 1.8.6 |
| avr-gcc | 7.3.0-atmel3.6.1-arduino7 |

The files were first built by the older `build.sh` in this directory (it uses the Arduino IDE's bundled CLI and
its installed core).

## Reproduce

```sh
scripts/build-firmware.sh            # needs arduino-cli on PATH; writes firmware/out/*.hex and SHA256SUMS
```

The script runs arduino-cli in a throw-away sandbox (its own data and sketchbook dirs, so an Arduino IDE
installation is untouched), installs the pinned core `arduino:avr@1.8.6` and compiles each sketch, equivalent to
`arduino-cli compile --fqbn arduino:avr:uno --output-dir <dir> firmware/<sketch>`. Environment overrides:
`ARDUINO_CLI`, `OUT` (output dir), `SANDBOX` (keep the downloaded core between runs).

Reproducibility check, 2026-12-16: arduino-cli 1.6.0 with core 1.8.6 produced all 12 files
**byte-identical** (same sha256) to the committed ones. The CLI version did not change the output; the pinned
core (with its bundled avr-gcc) determines it.

CI: the `firmware` job in `.github/workflows/ci.yml` (manual `workflow_dispatch` and weekly) rebuilds the files
and uploads them with `SHA256SUMS` as an artifact, so any drift is visible. It never gates a pull request.

## Licence and LGPL notes

- The sketches are Pinboard's own (GPL-3.0-only with the rest of the repository, see `NOTICE`).
- Every `.hex` contains compiled code of the **Arduino AVR core**
  ([LGPL-2.1-or-later](https://github.com/arduino/ArduinoCore-avr/blob/master/LICENSE.txt)) and **avr-libc**
  (BSD-style licence). Corresponding source: https://github.com/arduino/ArduinoCore-avr (tag `1.8.6`) and
  https://github.com/avrdudes/avr-libc . To obtain object files or relink against a modified core, rebuild with
  the script above: the build is reproducible (see above), so a modified core produces a modified hex.
- Full licence texts ship with the app and are in the repository: [`licenses/LGPL-2.1.txt`](../licenses/LGPL-2.1.txt)
  (GNU LGPL 2.1, verbatim from gnu.org) and [`licenses/avr-libc-LICENSE.txt`](../licenses/avr-libc-LICENSE.txt)
  (avr-libc, verbatim from its repository). Both are listed in About > Licences.
- The committed files are **test fixtures**. Eight of them (`blink_classic`, `adc_read`, `millis_pwm` and
  `serial_hello`, for both boards) are also bundled into the installers, because the app's Templates menu loads
  them at run time (`desktop/src-tauri/tauri.conf.json`, `bundle.resources`). For those, this file and `NOTICE`
  are the written source offer. The other four (`blink`, `serial_echo`) are used by tests only and are not in
  the installers.
- Policy (decision D4): keep the committed hex as fixtures and rebuild in CI from source for comparison.
