# Serial ports research (Roadmap Phase 5)

> Historical research notes (2026-11). They record the 0x2341 history. Current behaviour: the virtual port advertises Arduino's USB IDs only when the user turns on "Identify as an Arduino Uno/Mega" (default off); see `docs/serial-ports.md`.

Research only, no product code. Measured on macOS (Arduino IDE bundle, arduino-cli 1.2.0, serial-discovery 1.5.2/1.4.1 installed). Linux and Windows rows come from source and docs, not from a machine here ("unverified" where noted).

## 1. Summary

| OS | Approach | Root/admin | IDE lists it | Board auto-detect | Effort |
|----|----------|-----------|--------------|-------------------|--------|
| macOS | pty pair only (`/dev/ttysNNN`) | no | NO (measured) | n/a | low, but useless alone |
| macOS | symlink `~/ttyPinboard` -> pty | no | NO (measured) | n/a | low, useless |
| macOS | symlink/node `/dev/cu.pinboard` | yes, and `/dev` is devfs, likely not persistent (unverified) | would (regex matches `cu.*`) | no (no USB IDs) | fragile, not recommended |
| macOS/Linux | custom pluggable discovery + pty (user-level platform) | no | YES in principle (see 3); not yet built or tested | yes if discovery sends vid/pid, else manual pick | medium |
| Linux | pty + udev rule / `/dev/ttyUSB*` name | yes (udev, one-time) | yes | no | medium |
| Linux | tty0tty kernel module | yes (module load) | yes (`ttyACM*`-style names only if renamed) | no | high |
| Windows | com0com virtual pair | admin install, driver signing | yes ("Serial Port"/friendly name) | no | medium |
| Windows | HHD Virtual Serial Ports etc. | admin, paid license | yes | no | low, costs money |
| Windows | pluggable discovery + named pipe | none | IDE lists it, but avrdude needs a real COM path | n/a | not viable alone |

## 2. How the IDE discovers ports (sources)

The IDE (arduino-ide) delegates to arduino-cli, which runs the `serial-discovery` tool (github.com/arduino/serial-discovery) built on `bugst/go-serial`.

- macOS: `serial_darwin.go:17` filter `^(cu|tty)\..*` over `os.ReadDir("/dev")` (`serial_unix.go:293-328`). A pty slave is named `/dev/ttys000` (no dot), so it never matches. Measured: only `/dev/cu.*` entries appear in `board list` (the `tty.*` twins are hidden, presumably deduplicated by serial-discovery; not traced).
- Linux: `serial_linux.go:17` filter `(ttyS|ttyHS|ttyUSB|ttyACM|ttyAMA|rfcomm|ttyO|ttymxc)[0-9]{1,3}` over `/dev` top level only (directories skipped, so `/dev/pts/*` and `/dev/serial/by-id/*` are never scanned). `ttyS*` is kept only if it opens. Symlinks in `/dev` count if named like these. A symlink in `$HOME` never counts.
- Windows: `enumerator/usb_windows.go:120` uses SetupAPI class "Ports" (+ registry `SERIALCOMM`), friendly name from `SPDRP_FRIENDLYNAME`. Any driver in class Ports with a COMn name (com0com included) is listed. VID/PID is parsed only for USB-enumerated devices.
- No filtering of ports without VID/PID: such ports are listed (measured: Bluetooth `cu.*` shown with `"properties": {}`).
- In the IDE such a port shows as address only ("Unknown", no board). The user can pick a board manually in the board selector and select that port; upload then uses the board's `upload.tool.serial` with the port address (IDE behaviour from docs/knowledge, not driven here: no GUI automation was done).

## 3. Experiments on this Mac

Script: scratchpad `hold.py` (python3 `pty.openpty()`, symlink `~/ttyPinboard`, held 40 s, then removed). socat is not installed (nothing installed).

```
$ arduino-cli board list --format json        (pty open, symlink in $HOME present)
detected_ports: /dev/cu.debug-console, /dev/cu.JBLPARTYBOX310, /dev/cu.Bluetooth-Incoming-Port
  all protocol "serial", properties {}        -> /dev/ttys000 and ~/ttyPinboard NOT listed
$ avrdude -c arduino -p m328p -P /dev/ttys000 -b 115200 -n     (from the IDE's own avrdude)
ioctl("TIOCMGET"): Inappropriate ioctl for device
avrdude: stk500_getsync() attempt 1 of 10: not in sync: resp=0x00   (path was opened, no responder)
$ arduino-cli upload --port /dev/ttys000 -b arduino:avr:uno ...
(failed earlier on missing build input only; the port arg is not validated by the CLI)
```

Conclusions: (a) pty slave and home symlinks are invisible to discovery; (b) avrdude accepts any tty path and starts talking STK500 (so manual `--port` works, and the IDE accepts a port only if listed); (c) root needed for `/dev/cu.pinboard`: not tested (no sudo used), expected yes; macOS `/dev` is devfs, so a file there would not survive reboot without a helper (unverified).

### Modem lines on a macOS pty (measured, Python ioctls)
- `TIOCMGET` on both master and slave: ENOTTY (errno 25). `TIOCMBIS` (set DTR) on slave: ENOTTY. avrdude prints the same ENOTTY and carries on.
- Baud: `tcsetattr` on the slave is visible via `tcgetattr` on the master (speed B115200 read back). So the app can detect baud/line settings, but NOT DTR/RTS.
- Consequence for Phase 6: the app cannot see the IDE's DTR reset pulse on a pty. Design the upload reset as: detect the first STK500 sync byte (`0x30 0x20`) or the baud-open event on the master, then reset the emulated CPU into the bootloader. Optiboot's sync retries make this workable. Mega 2560 also needs no 1200-baud touch. Linux ptys behave similarly (TIOCMGET on a pty is also unsupported; unverified here), kernel module tty0tty and com0com DO carry DTR/RTS, so reset-by-DTR is possible there.

## 4. Pluggable discovery as a portable route

Spec: arduino-cli `docs/pluggable-discovery-specification.md` (HELLO/START/LIST/QUIT over stdin/stdout, ports with `address`, `label`, `protocol`, `protocolLabel`, `hardwareId`, `properties`); `docs/platform-specification.md:880-917` (`pluggable_discovery.required` / `pluggable_discovery.<id>.pattern` in a platform's `platform.txt`).

- A discovery tool is only started if some installed platform declares it. We cannot edit `arduino:avr` (managed by the user's board manager, overwritten on update).
- Plan to test next: ship a tiny user-level platform in the sketchbook, `~/Documents/Arduino/hardware/pinboard/avr/` (platform.txt, boards.txt, our discovery binary). `directories.user/hardware/VENDOR/ARCH` is the supported location (`platform-specification.md:22`). Our discovery prints a port with `protocol: serial`, `address` = pty slave path (any path), `label` "Pinboard Uno". The IDE would list it under "Serial Port" like a normal port. UNTESTED: whether a sketchbook platform's discovery starts alongside builtin discovery, and whether the IDE hands the odd path to avrdude unchanged (arduino-cli passes `{serial.port}`; expected yes from the avrdude test above).
- Cost: the user must install our platform folder once (our app can write it, no root). Its boards ("Pinboard Uno") would be separate board entries that reuse `arduino:avr` build tools via `compiler`/`tools` reuse or `core=arduino` references; the exact recipe needs a prototype. A simpler variant, if allowed: just a platform that declares `pluggable_discovery.required.0=pinboard:discovery` and copies the Uno board definition.
- Linux/macOS only for a pty address; on Windows there is no pty, avrdude needs a real COM name, so discovery alone does not help.

## 5. Board identification and USB IDs

Spec `pluggable-discovery-specification.md:305-402` and `platform-specification.md:604-611`: boards.txt declares `uno.upload_port.0.vid=0x2341 / pid=0x0043`; the CLI/IDE match port `properties.vid/pid`. Uno R3 is 2341:0043, Mega 2560 R3 is 2341:0042.

- Pro: IDE auto-selects "Arduino Uno" with no manual step, best learner UX. It works only through our own discovery (OS-level virtual ports have no USB IDs).
- Con: 2341 is Arduino SA's registered vendor ID. Claiming it in a virtual device is impersonation of a USB-IF assigned ID (trademark/ID-policy concern; low practical risk because it is local and never on a USB bus, but a lawyer-level question).
- Recommendation: do NOT claim 2341. Advertise our own `properties` with no vid/pid, plus a clear label, and let the user pick the board once (the IDE remembers per sketch). Revisit if shareholder wants zero-click, and ask Arduino for written permission first. Or have the sketch's board chosen by our own platform entry (section 4), which gives auto-selection without any USB ID.

## 6. Upload protocol per board (for Phase 6)
- Uno: optiboot, STK500v1, `avrdude -c arduino`, 115200 baud (arduino:avr `boards.txt`, `uno.upload.speed=115200`).
- Mega 2560: stk500v2 (`-c wiring`), 115200.
- Both are reset by DTR toggling on a real board. See section 3 for what a pty gives us (no DTR).

## 7. Windows details
- com0com (GPL-2.0, sourceforge) gives virtual pairs `COMx<->COMy`, class Ports, listed by SetupAPI. Windows 10/11 needs a signed driver: upstream builds are test-signed or signed by third parties (signature status and redistribution terms need checking before shipping, unverified). A GPL-3.0 app can ship GPL-2.0-or-later software; "GPL-2.0 only" would conflict, check the actual license text.
- Alternatives: HHD Virtual Serial Ports / Eltima VSPD (commercial per-seat or redistribution fees), usbipd-win/VHCI (USB level, would carry VID/PID, but heavy and needs driver install), own WDK driver (needs EV code signing cert plus Microsoft attestation signing).
- Costs (rough, verify): EV code-signing certificate ~250-500 USD/yr; Microsoft Partner Center attestation signing needs that EV cert; commercial virtual COM licenses vary (hundreds USD).
- Windows virtual driver install needs admin and a one-time documented setup (Roadmap Phase 5 already states this).

## 8. Recommendation per OS
- macOS: build a pty server in the app plus a user-level pluggable discovery platform (section 4); prototype first (half day) to confirm the IDE lists it. Fallback: document manual `--port`/pty path use only for CLI users. Do not require root.
- Linux: same pty plus discovery route (no root). Fallback for plain apps that scan `/dev`: documented udev rule creating `/dev/ttyACM-pinboard`-style symlinks (root, one time).
- Windows: com0com pair as documented optional setup; the app opens the second end. Decision on signing/licensing needed (below).
- All: use our own port label, no impersonated USB IDs; upload reset by sync detection, not DTR, on ptys.

## 9. Decisions needed from the shareholder
1. May we impersonate Arduino USB IDs 2341:0043/0042 (recommendation: no; instead own board entry via a user-level platform)?
2. Windows: accept com0com with a documented manual install (free, driver signing state to confirm), or pay for an EV certificate/commercial virtual COM (money)?
3. May the app write into the user's sketchbook `hardware/` folder (needed for the discovery route), or must the user copy it by hand?
4. Is "IDE shows the port after a one-time setup" acceptable on all OSes, versus a root/admin-installed helper (udev rule, kext-free)?
5. Approve a follow-up prototype task (discovery platform) before Phase 5 design is frozen.

## 10. Open items / unverified
- IDE GUI behaviour for ports with empty properties (not driven; arduino-cli output only).
- `/dev` symlink creation on macOS as root; Linux behaviours; Windows com0com signing and license text.
- Whether a sketchbook platform's pluggable discovery runs next to the builtin one (spec says all required discoveries of installed platforms start; test it).
