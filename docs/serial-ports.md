# Virtual serial port and IDE upload (Roadmap Phases 5 and 6)

Status: implemented and unit/integration tested with a pty client; **not yet driven by the real Arduino IDE** (see "Unverified").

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
- Verified with real avrdude 6.3.0-arduino17 (Arduino IDE bundle): Uno `-carduino` and Mega `-cwiring`, with and without `-V`, including a synthetic 0x3F000-byte Mega image (above 128 KB) written and verified. Reproduce: `PINBOARD_REAL_AVRDUDE=<avrdude> PINBOARD_AVRDUDE_CONF=<avrdude.conf> PINBOARD_SERIAL_TRACE=1 cargo test -p pinboard-desktop real_avrdude -- --ignored --nocapture`. EEPROM is not emulated.
- Linux (same code, never run), Windows (not implemented), pty hangup when the client disconnects mid-upload.
- Install copies a binary that must match the OS; packaging that binary is Phase 7. The shipped Arduino USB IDs are to be revisited before public release.
- Not reflected: RX/TX board LEDs for port traffic.
