# Virtual serial port prototype (Roadmap Phase 5)

> Historical prototype notes. Advertising `vid 0x2341` below is now opt-in (setting `identify_as_arduino`, default off); with it off the port has no vid/pid. Current behaviour: `docs/serial-ports.md`.

Result: a pty slave created by our code appeared in `arduino-cli board list` (1.2.0, IDE-bundled) as **Arduino Uno (arduino:avr:uno)**, with no root, via a user-level pluggable-discovery platform in the sketchbook. All tests ran in a sandbox (config with `directories.user/data/downloads` in the scratchpad; `arduino:avr` copied read-only from `~/Library/Arduino15`; the CLI downloaded `builtin:*` discovery tools into the sandbox only).

## Structure
- `discovery/` crate `pinboard-discovery` (GPL-3.0-only, deps: serde_json). Binary speaks the discovery protocol; lib has `state` (port files), `protocol`, `install`, `sys` (only `unsafe`: `kill(pid,0)`).
- `discovery/platform/{platform.txt,boards.txt}`: platform template. `platform.txt` keeps `builtin:serial-discovery`/`mdns-discovery`, adds `pluggable_discovery.pinboard.pattern="{runtime.platform.path}/bin/pinboard-discovery"`, and `pluggable_monitor.required.serial=builtin:serial-monitor`.
- Installed layout: `<sketchbook>/hardware/pinboard/avr/{platform.txt,boards.txt,bin/pinboard-discovery}`. Verified: this loads with no package index (`core list` shows `pinboard:avr 0.1.0`). The `pluggable_discovery.<id>.pattern` form works; `required.N=pinboard:tool` would need an index.
- Install: `discovery::install::install(sketchbook, discovery_bin)` for the app, or `pinboard-discovery --install <sketchbook>`.
- State dir: `PINBOARD_PORTS_DIR`, else `~/Library/Application Support/pinboard/ports` (macOS) / `~/.config/pinboard/ports`. One `<id>.json` per port: `{"address","board":"uno"|"mega2560","pid"}`. App uses `state::write_port` (atomic rename) / `remove_port`. Entries with dead pids are deleted and dropped.
- Advertised port: protocol `serial`, label = address, `vid 0x2341`, `pid 0x0043` (Uno) / `0x0042` (Mega), `serialNumber`/`hardwareId` = port id.
- Hardening: `address` is validated (absolute path to a character device after following symlinks; on Windows `COM<n>` or `\\.\COM<n>`), otherwise the entry is ignored, so a local process cannot make arduino-cli/avrdude open an arbitrary file. Port files must be regular files of at most 4096 bytes (symlinks ignored). Input lines are capped at 8 KiB (longer lines get a `command_error`). State dir also honours an absolute `XDG_CONFIG_HOME` (Linux) and `%APPDATA%` (Windows); with no usable dir the tool still answers HELLO and lists no ports.
- Install is atomic and idempotent (copies via temp file + rename, skips the copy when source is the installed binary) and refuses to overwrite a foreign `hardware/pinboard/avr/platform.txt` (`AlreadyExists`). `--uninstall <sketchbook>` / `install::uninstall` removes only our files and empty parents. The app must call `install` again at startup and on every update so the tool matches the app version.

## Experiment results (macOS)
1. `board list` with a pty (`/dev/ttys002`) + port file: listed as `serial`, "Pinboard virtual serial port", matching board `Arduino Uno arduino:avr:uno` (detected via `uno.upload_port.0.vid/pid` of `arduino:avr`; our boards.txt needs no entry). Mega file (pid 0x0042) matched "Arduino Mega or Mega 2560".
2. Upload: `arduino-cli upload -b arduino:avr:uno -p /dev/ttys000 --input-dir ... --verbose` ran avrdude as
   `avrdude -C<avrdude.conf> -v -V -patmega328p -carduino -P/dev/ttys000 -b115200 -D -Uflash:w:<sketch>.hex:i`
   It opened the pty, logged `ioctl("TIOCMGET"): Inappropriate ioctl for device`, then `stk500_getsync() attempt N of 10: not in sync` (no responder, expected). This is the Phase 6 surface: STK500v1 (optiboot) at 115200; the first bytes are `0x30 0x20` sync; there is no DTR (see research doc), so reset on first sync byte. The CLI does not validate the `-p` path against discovery for upload.
3. `board list --watch`: add event on port file creation; remove event ("Verbindung getrennt") when the owner pid died (within about 500 ms to 1 s). File deletion uses the same diff path (unit-tested, not separately observed live).

## Protocol finding
arduino-cli 1.2.0 sends `HELLO 1 "arduino-cli arduino-cli/1.2.0"` then `START_SYNC` directly, with no `START`. The tool therefore treats LIST and START_SYNC as implicitly starting (an earlier strict version failed with "Discovery not started").

## Works / does not
- Works: listing, board detection, add/remove events, avrdude reaching the pty with the expected command line.
- Not tested: Arduino IDE 2.x GUI (CLI only; same backend), a real STK500 responder, serial monitor, pids reused by another process (pid check only).
- Windows: `pid_alive` is a stub (always true); pty does not exist, discovery cannot help (avrdude needs a COM name); use com0com and the builtin discovery.
- Linux: same design should work (state dir `~/.config/pinboard/ports`, pty from `posix_openpt`); unverified here. Binary needs a per-OS/arch build in `bin/`.
- Open: shipping `vid 0x2341` impersonates Arduino's ID (shareholder-approved, revisit before public release); app must keep the master fd open so the pty stays alive, and write the port file after opening it.
