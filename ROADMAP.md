# Pinboard Roadmap

An open-source, desktop Arduino simulator for learning and professional use.
Users pick a board, build circuits on a breadboard, and run sketches written in the Arduino IDE through a virtual serial port.

## Guiding decisions

- **Language:** Rust for the emulator core and the desktop app.
- **Platforms:** Windows, macOS, and Linux.
- **Fidelity:** Cycle-accurate timers and serial. Other peripherals are behavior-level at first.
- **Boards in v1:** Arduino Uno (ATmega328P) and Arduino Mega 2560 (ATmega2560).
- **Components:** Stored as folders in a `components/` directory, each with an editable `component.toml`.
- **IDE:** Arduino IDE 2.x.
- **License:** Core crate dual-licensed MIT or Apache-2.0. Desktop app under GPL-3.0.
- **Repository:** Personal GitHub account.

## Phase 0: Board data

**Goal:** A verified, editable definition for each board, stored as data rather than code.

- [ ] Define the board file format, e.g. `boards/uno/board.toml` and `boards/mega2560/board.toml`.
- [ ] Collect voltages, flash, SRAM, and per-pin current from the ATmega328P and ATmega2560 datasheets.
- [ ] Collect the pin functions from the official pinout PDFs: digital pins, PWM channels and their timers, analog channels, UART/SPI/I2C pins, and external interrupt pins.
- [ ] Collect the physical layout for the 2D view: header positions and board dimensions.
- [ ] Cross-check each value against two sources.

**Known details to verify:**

- Mega: 54 digital pins. Analog inputs A0–A15 map to digital pins 54–69.
- Uno: 14 digital pins and 6 analog inputs.

**Already confirmed from official Arduino pages:**

| Field | Uno Rev3 | Mega 2560 Rev3 |
|---|---|---|
| Microcontroller | ATmega328P | ATmega2560 |
| Digital I/O pins | 14 | 54 |
| PWM pins | 6 | 15 |
| Analog input pins | 6 | 16 |
| Clock | 16 MHz | 16 MHz |
| EEPROM | 1 KB | 4 KB |
| Serial ports (UARTs) | — | 4 |

**Still to collect:** operating and input voltage, flash, SRAM, per-pin current, and dimensions.

**Done when:** Both boards load from their files, and their pin counts match the datasheets.

## Phase 1: CPU core

**Goal:** Run compiled firmware on the emulated chip.

- [ ] Create the `core` crate with no GUI dependencies.
- [ ] Implement the instruction set from the AVR Instruction Set Manual (DS40002198).
- [ ] Load `.hex` files into flash, using memory sizes from Phase 0.
- [ ] Test each instruction group against avr8js or simavr running the same program.

**Done when:** A blink program runs on both the Uno and Mega configurations.

## Phase 2: Peripherals

**Goal:** The chip's I/O behaves like real hardware.

- [ ] GPIO.
- [ ] Timer0, which drives `millis()` and `delay()`.
- [ ] The other timers.
- [ ] USART for serial output, plus interrupts.
- [ ] ADC and PWM.
- [ ] I2C and SPI.

Each peripheral gets tests against the reference emulator.

**Done when:** `Serial.println` output, `analogWrite`, and `millis()` match the reference.

## Phase 3: Breadboard and components

**Goal:** Parts can be placed on a grid and react to pins.

- [ ] Breadboard model: rows, columns, power rails, and the center gap, with net calculation.
- [ ] Component loader: scan the `components/` folder and parse each `component.toml`.
- [ ] Built-in behaviors: `led`, `pushbutton`, `resistor`, `jumper`.
- [ ] Grid placement rules: the board and breadboard snap to grid cells.

**Done when:** An LED wired through a resistor lights when its pin goes high.

## Phase 4: Desktop app

**Goal:** A usable app with the Pinboard layout.

- [ ] egui window with a canvas for the 2D build.
- [ ] Board selector, code panel, and run/stop control.
- [ ] Drag-and-drop placement of components from the library.
- [ ] Serial monitor panel for the emulated port.

**Done when:** A student can pick a board, wire an LED, and run a sketch inside the app.

## Phase 5: Virtual serial ports

**Goal:** The IDE and other apps can talk to the emulated board through a normal port.

- [ ] macOS and Linux: pseudo-terminal pairs.
- [ ] Windows: a virtual COM pair driver, with setup documented.
- [ ] List all serial ports in the app, and allow connecting to ports used by other apps.
- [ ] Test board detection in Arduino IDE 2.x, since virtual ports lack the USB IDs the IDE uses to identify boards.

**Done when:** IDE 2.x shows the virtual port, and the serial monitor receives output.

## Phase 6: IDE upload

**Goal:** Clicking Upload in the IDE programs the virtual board.

- [ ] Implement the bootloader protocol the IDE uses to upload, for both boards.
- [ ] Write uploaded data into emulated flash and restart the program.

**Done when:** An upload from the IDE runs on the virtual board with no manual `.hex` loading.

## Phase 7: Release

**Goal:** Public, installable builds.

- [ ] Installers for Windows, macOS, and Linux.
- [ ] Code signing and notarization.
- [ ] Contributor guide, component format documentation, and an example component.
- [ ] Publish under the personal GitHub account with the license split above.

## Open questions

- Whether to add a scripting option for custom component behavior after the built-in behaviors exist.
- Which Mega peripherals to prioritize if Phase 2 runs long.
