# Virtual serial port and IDE upload (Roadmap Phases 5 and 6)

Status: implemented and unit/integration tested with a pty client; discovery verified against the Arduino IDE's own arduino-cli; the IDE GUI itself is not driven (see "Unverified").

## What you do (user steps)
1. In Pinboard open a project: pick a board card on the start screen (an unsaved scratch project counts) or open a saved one. Program mode must be off (default).
2. Click the status-bar chip "IDE port: not installed", then **Install Arduino IDE connection** (one time; copies a small helper into `<sketchbook>/hardware/pinboard/avr`, default `~/Documents/Arduino`; nothing is written before the click).
3. Only after the first install: restart the Arduino IDE if it was open, because it loads sketchbook hardware (`hardware/`) at startup.
4. Tools > Port > "Pinboard virtual serial port" > `/dev/ttysNNN` (shown as Arduino Uno / Mega 2560). The path changes when the board or project changes; reselect it.
Chip states: not installed / pick a board (installed, no project open) / ready (exposed, shows the path) / hidden (Program mode on).

## Why it did not show up (fixed)
- The discovery binary was not built or bundled: the app looked for `pinboard-discovery` next to the executable, which `cargo build -p pinboard-desktop` and the dmg never produced, so install failed. Now `desktop/src-tauri/build.rs` builds it and stages it as a Tauri `externalBin` sidecar (also searched in `../Resources` and `binaries/`).
- Scratch projects never exposed the port: the backend only knew saved projects. The UI now tells it (`serial_scratch_board`), so the start-screen card exposes the port.

## Verified (scripts/ide-visibility-check.sh)
With the IDE bundle's arduino-cli 1.2.0, scratch sketchbook/data/ports dirs: before install the port is not listed; after install `arduino-cli board list` lists the pty with protocol serial, vid 0x2341, pid 0x0043 and matches `arduino:avr:uno` (Mega: pid 0x0042, `arduino:avr:mega`). The IDE shows the board name only when the 'Arduino AVR Boards' core is installed; without it the port is still listed but unnamed. With Program mode on it is gone. The discovery protocol (HELLO/START/LIST/START_SYNC/QUIT) works against the real client.

## How it works
- `desktop/src-tauri/src/serial_ports.rs` opens a pty pair (macOS/Linux, `libc`), keeps the master in a backend thread (plus a held slave fd so the master never sees a hangup) and writes `<ports dir>/pinboard-<pid>.json` for the `pinboard-discovery` tool (see `serial-ports-prototype.md`). The IDE lists the slave path as Uno (2341:0043) or Mega 2560 (2341:0042).
- Exposure rule: the port exists only while a project is open and `program_owns_board()` is false. Enabling Program mode drops the port (file removed); disabling it creates a new one. `Backend::serial_sync()` runs after project open/create and `set_program_mode_enabled`.
- Data path: bytes from the port go to `engine::bootloader::Router`; normal traffic becomes `Command::SerialRx` for USART0; USART0 output (snapshot `serial_tx`, usart 0) is forwarded to the port by `poll_snapshot`. No port output while a bootloader session is active.
- Upload and sync trigger: ptys carry no DTR, so the sync itself is the reset, and plain text must never trigger it. The router holds candidate bytes and enters the bootloader only after three consecutive GET_SYNC pairs (`30 20 30 20 30 20`, Uno) or one complete, checksum-valid SIGN_ON frame (`1B seq 00 01 0E 01 cs`, Mega). Real avrdude 6.3 sends exactly that: three `30 20` about 250 ms apart (two drained probes, then the retry loop), then the first command at once; for `-cwiring` a single SIGN_ON frame. Anything else (`0 `, `value 0 \n`, one or two syncs then other data) is released to USART0 unchanged and in order, either at the first mismatching byte or after 600 ms idle (so a lone `0 ` typed into the monitor reaches the sketch with up to 0.6 s delay). On entry only the last sync is answered. The sketch is stopped, the responder (`engine/src/bootloader/stk500v1.rs`, `stk500v2.rs`) buffers pages, and on leave-progmode `Command::Program` loads the image (hex round trip, reset) and runs it. A stalled session aborts after 5 s and the previous run state (running or stopped) is restored. A V2 frame with a bad checksum is answered with ANSWER_CKSUM_ERROR (0xB0). Writes beyond the flash size are ignored; an unknown STK500v1 GET_PARAMETER returns 3 like optiboot.
- The pty path (`/dev/ttys###`) changes every time the project or board is switched (a new port is created); the Arduino IDE must refresh its port list and reselect the port.
- Protocols: Uno STK500v1 (GET_SYNC, GET/SET parameters, SET_DEVICE(_EXT), ENTER/LEAVE_PROGMODE, LOAD_ADDRESS, PROG_PAGE/READ_PAGE flash, READ_SIGN, UNIVERSAL); Mega STK500v2 framing (SIGN_ON, ISP enter/leave/chip erase, LOAD_ADDRESS with the extended flag, PROGRAM/READ_FLASH_ISP, SPI_MULTI signature reads). EEPROM is accepted and ignored.

## Commands
`serial_port_status` -> `{state: not_installed|installed|exposed|blocked|unsupported, installed, port, sketchbook, board, message}`; `serial_port_install` (explicit user action; copies `platform.txt`, `boards.txt`, `bin/pinboard-discovery` into `<sketchbook>/hardware/pinboard/avr`, returns the paths written, idempotent, refuses a foreign platform); `serial_port_uninstall`. UI: status-bar chip and panel in `desktop/ui/src/lib/serial/`.

## Configuration (all overridable, tests use temp dirs only)
`PINBOARD_SKETCHBOOK` (default `~/Documents/Arduino`), `PINBOARD_PORTS_DIR`, `PINBOARD_DISCOVERY_BIN` (default: `pinboard-discovery` next to the app executable). Never point tests at the real sketchbook.

## Windows
Stub: status `unsupported`, "needs com0com". Setup: install com0com, create a pair (for example COM20 and COM21), select one in the IDE; the app side connecting to the other is not implemented yet. Pair names are not yet configurable in code.

## Unverified / remaining
- Real Arduino IDE 2.x or `arduino-cli upload` against the live app (Upload and serial monitor); tested only with fake clients.
- Verified with real avrdude 8.0-arduino.1 (8.0.0-arduino1, current IDE 2.x bundle; the only version on the dev machine). IDE flags: `-v -V -patmega2560 -cwiring -b115200 -D -Uflash:w:x.hex:i` (Mega) and `-patmega328p -carduino` (Uno), with and without `-V`, plus a >128 KB image: rc=0, D13 toggles. avrdude 8 for `-cwiring` sends one SIGN_ON frame, then ENTER_PROGMODE and CMD_READ_SIGNATURE_ISP (0x1B, pollIndex 4) per signature byte; the Mega responder also answers READ_FUSE/LOCK/OSCCAL_ISP (0x18/0x1A/0x1C) and GET_PARAMETER HW 15 / SW 2.10. Its Uno `-carduino` trace is `30 20` x3, `41 81`, `41 82`, `42`, `45`, `50`, `75`, then pages (unchanged from 6.3). Replayed request traces live in `engine/src/bootloader/tests.rs`. Earlier verified with avrdude 6.3.0-arduino17 (Arduino IDE bundle): Uno `-carduino` and Mega `-cwiring`, with and without `-V`, including a synthetic 0x3F000-byte Mega image (above 128 KB) written and verified. Reproduce: `PINBOARD_REAL_AVRDUDE=<avrdude> PINBOARD_AVRDUDE_CONF=<avrdude.conf> PINBOARD_SERIAL_TRACE=1 cargo test -p pinboard-desktop real_avrdude -- --ignored --nocapture`. EEPROM is not emulated.
- Linux (same code, never run), Windows (not implemented), pty hangup when the client disconnects mid-upload.
- Install copies a binary that must match the OS; packaging that binary is Phase 7. The shipped Arduino USB IDs are to be revisited before public release.
- Universal macOS builds (`universal-apple-darwin`) would need two sidecars, one per arch (`binaries/pinboard-discovery-<triple>`); build.rs stages only the target triple it builds for. Not handled.
- Not reflected: RX/TX board LEDs for port traffic.
