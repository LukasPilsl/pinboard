# Firmware fixtures

Real compiled programs used as test input for the `core` CPU emulator.

- `blink/blink.ino`: Phase 1 blink. No Timer0, Serial or `delay()`. Toggles D13 (PB5 on the Uno, PB7 on the Mega) through `PINB`, with one `_delay_ms(1)` per loop.
- `blink_classic/blink_classic.ino`: the classic Arduino Blink (`digitalWrite` + `delay(1000)`, LED on for 1 s, off for 1 s). It uses Timer0 and is the Blink template the desktop app loads (`out/blink_classic_*.hex`). Keep the Phase 1 `blink` for the raw-timing tests; at 1x its 1 ms toggle only averages to half brightness.
- `serial_hello/`, `millis_pwm/`, `adc_read/`: Phase 2 sketches (Serial, analogWrite and millis, analogRead), read by `core/tests/e2e_firmware.rs`. Hex files are `out/<sketch>_uno.hex` and `out/<sketch>_mega2560.hex`; `build.sh` builds every sketch.
- `out/blink_uno.hex`, `out/blink_mega2560.hex`: the committed build outputs, read by `core/tests/cpu_blink_hex.rs` with `include_str!`.
- The desktop app lists `out/*_uno.hex` / `out/*_mega2560.hex` in its Examples menu (label = file name without the board suffix), so a new sketch built by `build.sh` shows up automatically.

## Rebuild

```sh
firmware/build.sh
```

The script compiles the sketch for `arduino:avr:uno` and `arduino:avr:mega` with the Arduino IDE's `arduino-cli` and copies the `.hex` files into `firmware/out/`. Output must match the committed files for the same toolchain.

Overrides: `ARDUINO_CLI=/path/to/arduino-cli` and `ARDUINO15=/path/to/Arduino15` (config dir). The script never runs `core install` or `core update`.

## Toolchain

| Tool | Version |
|---|---|
| arduino-cli | 1.2.0 (bundled with Arduino IDE 2.x) |
| Arduino AVR core (`arduino:avr`) | 1.8.6 |
| avr-gcc | 7.3.0-atmel3.6.1-arduino7 |

The toolchain is installed by the Arduino IDE under `~/Library/Arduino15`. Nothing is installed by this repository.

## License

The `.hex` files contain code from the Arduino AVR core, which is LGPL-2.1 and avr-libc (modified BSD license). They are test fixtures only and are not part of the `core` crate's sources. The `core` crate (MIT OR Apache-2.0) does not depend on them at runtime.
