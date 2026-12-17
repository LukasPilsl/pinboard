Changes in this release: see the commit history since the previous tag.

**Pinboard v@VERSION@ — pre-release.** A circuit simulator for Arduino boards: build a circuit on a breadboard, run sketches from Arduino IDE 2.x through a virtual serial port.

## What is new

This is Pinboard @VERSION@, a pre-release of the circuit simulator. The install steps below apply to this version.

> These builds are **not code-signed yet**. Your OS will ask for a one-time confirmation on first launch (steps below). That is expected, not a sign the file is broken.

## Install

### 1. Pick your file

| Your system | Download |
|---|---|
| macOS, Apple silicon (M1 or newer) | `Pinboard_@VERSION@_aarch64.dmg` |
| macOS, Intel | `Pinboard_@VERSION@_x64.dmg` |
| macOS, not sure | `Pinboard_@VERSION@_universal.dmg` (works on both) |
| Windows 10/11, 64-bit | `Pinboard_@VERSION@_x64-setup.exe` |
| Debian / Ubuntu / Mint, x86_64 | `Pinboard_@VERSION@_amd64.deb` |
| Debian / Ubuntu, ARM (aarch64) | `Pinboard_@VERSION@_arm64.deb` |
| Any other Linux, x86_64 | `Pinboard_@VERSION@_amd64.AppImage` |
| Any other Linux, ARM (aarch64) | `Pinboard_@VERSION@_aarch64.AppImage` |

### 2. (Recommended) Verify the download

Compare the hash with the matching line in `SHA256SUMS` from this release.

```sh
# macOS / Linux
shasum -a 256 Pinboard_@VERSION@_universal.dmg
# Windows (PowerShell)
Get-FileHash .\Pinboard_@VERSION@_x64-setup.exe -Algorithm SHA256
```

### 3. Install

**macOS**
1. Open the `.dmg` and drag **Pinboard** into **Applications**.
2. Right-click (or Control-click) Pinboard in Applications, choose **Open**, then **Open** again in the dialog. Double-clicking the first time only shows a warning.
3. If macOS says the app "is damaged" or "cannot be verified", remove the quarantine flag once and open it again:
   ```sh
   xattr -dr com.apple.quarantine /Applications/Pinboard.app
   ```

**Windows**
1. Run `Pinboard_@VERSION@_x64-setup.exe`.
2. If a blue **Windows protected your PC** (SmartScreen) window appears, click **More info**, then **Run anyway**.
3. Pinboard needs the Microsoft Edge WebView2 runtime. It is already part of Windows 11 and current Windows 10, and the installer downloads it if it is missing.

**Linux**
```sh
# Debian, Ubuntu and derivatives
sudo apt install ./Pinboard_@VERSION@_amd64.deb      # or _arm64.deb

# any distribution
chmod +x Pinboard_@VERSION@_amd64.AppImage
./Pinboard_@VERSION@_amd64.AppImage                  # or the aarch64 file
```
If the AppImage will not start, install FUSE 2 (`sudo apt install libfuse2`) or run it with `--appimage-extract-and-run`.

### 4. First run

Open Pinboard, pick a board (Uno or Mega 2560), place parts from the palette, wire them, and press Run. Building and simulating circuits needs nothing else installed.

**What else you may need**
- **Compiling your own sketches** (Verify/Upload in Program mode, or uploading from the Arduino IDE) needs `arduino-cli` with the `arduino:avr` core. The easiest way is to install the free [Arduino IDE 2.x](https://www.arduino.cc/en/software), which bundles it; Pinboard finds that copy automatically. Pinboard does not install it for you.
- **Linux AppImage:** a recent distribution with WebKitGTK 4.1 (`libwebkit2gtk-4.1`); the `.deb` pulls its dependencies in through `apt`.
- **Windows:** WebView2 (see above, usually already present).

### 5. Use it with Arduino IDE 2.x (optional)

Pinboard offers a virtual serial port (macOS and Linux).
1. Start Pinboard and open the serial panel (IDE connection). Keep Pinboard running while you use the IDE.
2. In Arduino IDE 2.x install the **Arduino AVR Boards** core (Boards Manager) if you have not already.
3. Choose the Pinboard port under **Tools > Port**, and pick **Arduino Uno** or **Arduino Mega or Mega 2560** once under **Tools > Board**.
4. Upload and open the Serial Monitor as usual.

Optional: turn on **Identify as an Arduino Uno/Mega** in the same panel so the IDE detects the board by itself (restart the IDE afterwards). It is off by default because it makes the port use Arduino's USB IDs; Pinboard is not affiliated with Arduino.

## Known limits of this pre-release

- Builds are unsigned and have only been run on macOS by the author. Windows and Linux installers are built by CI and untested on real machines: please report problems.
- The virtual serial port works on macOS and Linux (Linux not yet run). **Windows has no virtual serial port yet**, so the Arduino IDE connection is not available there.
- The Arduino IDE end-to-end flow has not been verified with the IDE's GUI.

## Updates and privacy

Pinboard can check GitHub for newer releases (one request to `api.github.com`, no personal data). You can turn it off in **About**.

## Report a problem

Open an [issue](https://github.com/LukasPilsl/pinboard/issues). Include your OS, the installer file name and what happened.

Source: this tag. Licences: GPL-3.0 (app), MIT OR Apache-2.0 (`core`); see `NOTICE`. Arduino is a trademark of Arduino SA; Pinboard is an independent project, not affiliated with or endorsed by Arduino.
