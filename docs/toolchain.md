# Toolchain backend (arduino-cli)

Code: `app/src/toolchain/` (no UI dependencies). Pinboard compiles sketches by
running the external `arduino-cli` (GPL-3.0, like the app) as a child process.
We do not redistribute it yet and link nothing from it.

## Locating the CLI (`locate::find_cli`)
First candidate that passes `<cli> version --format json` (5 s timeout) wins:
1. env `PINBOARD_ARDUINO_CLI` (full path; a relative path resolves against the current working directory),
2. `arduino-cli` next to the Pinboard executable (future bundling),
3. `PATH` (the first `arduino-cli` found there is run, so PATH must be trusted),
4. IDE 2.x locations (best effort, unverified except macOS):
   macOS `/Applications/Arduino IDE.app/Contents/Resources/app/lib/backend/resources/arduino-cli`;
   Windows `%LOCALAPPDATA%\Programs\Arduino IDE\resources\app\lib\backend\resources\arduino-cli.exe`;
   Linux `/opt/arduino-ide/...`, `~/.local/share/arduino-ide/...` (same relative path).

`locate::has_core(cli, "arduino:avr")` uses `core list --format json`;
`locate::data_dir` parses `config dump --format json` (`directories.data`).

## Compiling (`compile::compile`)
`CompileJob` = sketch (existing folder, or in-memory text written to a temp
`<name>/<name>.ino`), FQBN, extra flags. Runs
`arduino-cli compile --no-color --fqbn F --build-path TMP --output-dir TMP [flags] -- SKETCH`
on a background thread; returns a `CompileHandle`:
- `events`: `CompileEvent::Line(Stdout|Stderr, text)` then `Finished(Result)`.
- `cancel()` kills the child (checked every 10 ms); dropping the handle cancels.
  avr-gcc grandchildren may run to completion on their own.
- Timeout (default 5 min) and output cap (default 8 MB) kill the child.
- `CompileResult`: `success`, `hex_path`/`hex_text` (`*.ino.hex`, never
  `with_bootloader`), `sketch_size`, `diagnostics`, `raw_output`, `duration`.
- Errors: `CliNotFound`, `CoreMissing { fqbn }`, `InvalidJob`, `Cancelled`,
  `Timeout`, `OutputTooLarge`, `NoHex`, `Io`.
- `extra_args` allowlist: `--warnings <none|default|more|all>` (or
  `--warnings=all`), `-v`/`--verbose`, `--clean`, `--optimize-for-debug`,
  `--quiet`. Anything else returns `InvalidJob` before the CLI runs.
- Exit 0 without a valid `*.ino.hex` is `Err(NoHex)`, never success.
- Work dirs are created with `create_dir` (never reused, mode 0700 on unix).
- Sketch folders chosen by the user (`SketchSource::Dir`) are used as is;
  symlinks are followed.
The build dir is deleted afterwards. The hex lives in `CompileResult::out_dir`
(an `OutDir` guard): the whole temp dir is removed when the result is dropped;
call `OutDir::keep()` to keep it and get the output folder.

FQBNs: Uno `arduino:avr:uno`; Mega 2560 `arduino:avr:mega` (default CPU is the
ATmega2560). Constants in `toolchain/mod.rs`.

## Diagnostics
`diagnostics::parse` reads `file:line:col: error|warning|note|fatal error:
msg`, `undefined reference to ...` (no line) and tool errors (`collect2: ...`);
absolute paths below the sketch folder become relative (`bad.ino`). Size lines
are recognized by their `(N%)` figure so localized CLI output works (German
verified). Note gcc may report a syntax error on the line after the cause.

## Sketches (`sketch`)
Names are `[A-Za-z0-9_-]`, max 63, no leading `-` (path traversal rejected), and not a Windows reserved name
(CON, PRN, AUX, NUL, COM1-9, LPT1-9, case-insensitive, also with extension).
Default sketchbook `~/Documents/Arduino` (macOS/Windows) or `~/Arduino`.
Writes are atomic (temp file + rename). Examples: repo `firmware/*/*.ino` and
the IDE's `Examples/<Category>/<Name>/<Name>.ino` next to the CLI (read-only).

## Not done / later
No network: a missing `arduino:avr` core yields `CoreMissing`. Plan: a
consent dialog showing the download size and source, then
`arduino-cli core install arduino:avr` with progress, only after the user
agrees. Bundling the CLI needs a GPL-3.0 notice and source offer.
