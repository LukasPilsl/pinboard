# Board file format

`boards/<name>/board.toml`, loaded by `pinboard_core::board::Board::load`. Unknown keys are rejected at every level,
and malformed TOML is a parse error.

Top level: `name`, `mcu`, `digital_pins` (count, D0..), `analog_pins` (count), optional `clock_hz`, `uarts` (count),
`unverified` (list of field paths with fewer than two sources, see below).

Tables (all optional until data entry):
- `[voltages]`: `operating_v`, `vin_recommended_min_v`, `vin_recommended_max_v`, `vin_limit_min_v`, `vin_limit_max_v`
- `[memory]`: `flash_bytes`, `sram_bytes`, `eeprom_bytes`
- `[current]`: `per_pin_ma`, `total_ma` (optional), `3v3_ma`
- `[layout]`: `width_mm`, `height_mm`, `[[layout.headers]]` with `name`, `x_mm`, `y_mm`, optional `rows`, `cols`, `pins`

## Header pins

`pins` lists the pin names of a header in printed pinout order, left to right, or column-major for 2-row headers
(each column is two consecutive entries, even D number first). Coordinates are Eagle board coordinates in mm (origin
lower left, Y up; a screen with Y down must use `height_mm - y`). `x_mm`,`y_mm` is the Eagle element origin, which is
the CENTER of the footprint, not pad 1. All positions below are checked against the Eagle `.brd` files (Uno
UNO-TH_Rev3e.brd, Mega MEGA2560_Rev3e.brd); the pitch is 2.54 mm.

Rotation in the `.brd` only decides which pad number sits where; `pins` is already in left-to-right order, so
consumers need no rotation field.
- 1-row headers (`rows = 1`, `n = cols`), any rotation: `pins[i]` is at `x = x_mm + (i - (n-1)/2) * 2.54`,
  `y = y_mm`. Unrotated headers (Uno POWER, AD; Mega POWER, ADCL, ADCH, JP6) have pad 1 = `pins[0]`. R180 headers
  (Uno IOH, IOL; Mega PWML, COMMUNICATION) have pad 1 = `pins[n-1]`, so pad numbers run toward -x. Mega JP6 is NOT
  rotated in the `.brd` (its pad 1 is SCL = `pins[0]`), unlike Uno IOH.
  Checks: Uno POWER pad 1 (`pins[0]`) at 36.83 - 8.89 = 27.94 and pad 8 (`pins[7]`) at 45.72; Uno IOH pad 1 (D8,
  `pins[9]`) at 30.226 + 11.43 = 41.656 and pad 10 (`pins[0]`, SCL) at 18.796; Mega JP6 pad 1 (SCL) at 18.796 and pad
  10 (D8) at 41.656.
- Mega XIO (`rows = 2`, `cols = 18`, R270): pad p = `pins[p-1]`. With `k = i / 2` (integer division), `pins[i]` is
  at `x = x_mm - 1.27` for even `i` and `x_mm + 1.27` for odd `i`, and `y = y_mm + 21.59 - 2.54 * k`. So the
  columns run toward -y (pad 1 at the top, y = 50.8), the left column (x = 93.98) holds the even D numbers (D22, D24,
  ...) and the right column (x = 96.52) the odd ones.
  Checks (.brd package 2X18 pad p at local (-21.59 + 2.54 * floor((p-1)/2), -1.27 for odd p, +1.27 for even p); R270
  maps local (x, y) to (y, -x)): pad 1 (`pins[0]`, 5V) at (93.98, 50.8); pad 2 (`pins[1]`, 5V) at (96.52, 50.8); pad
  35 (`pins[34]`, GND) at (93.98, 7.62); pad 36 (`pins[35]`, GND) at (96.52, 7.62).

`[[pins]]` entries: `name` ("D13", "A0"), `digital` (index; analog pins continue after the digital ones), `port` (one
uppercase letter A-L, e.g. "B"), `bit` (0-7), optional:
- `pwm = { timer = 0, channel = "A" }`: `channel` is `"A"`, `"B"` or `"C"`
- `analog` (channel number)
- `uart = { n = 0, role = "rx" }`: `n` must be below the board's `uarts`; `role` is `"rx"` or `"tx"`
- `spi`: `"mosi"`, `"miso"`, `"sck"` or `"ss"`
- `i2c`: `"sda"` or `"scl"`
- `ext_interrupt` (n)

`unverified` entries must be known field paths:
- a board field path from the list above, e.g. `"memory.flash_bytes"`, `"voltages.vin_recommended_min_v"`, `"pins"`
- `"pins.<name>.<field>"` where `<name>` is an existing pin and `<field>` is a pin field, e.g. `"pins.D13.port"`,
  `"pins.D13.uart.n"`, `"pins.A0.analog"`

Anything else is a validation error.

Validation (`Board::validate`, run by the loader): no duplicate names, digital indexes or port/bit pairs; port and bit
in range; digital pin count equals `digital_pins`; analog pin count equals `analog_pins`; analog channel n sits at
digital index `digital_pins + n` (Uno A0-A5 = 14-19, Mega A0-A15 = 54-69); uart `n` below `uarts`; `unverified`
entries are known paths. Header `pins` (see Header pins): `D<n>`/`A<n>` names must exist in `[[pins]]`, other names must be one of NC, GND, 5V, 3V3, VIN, IOREF, RESET, AREF, SCL, SDA (case-sensitive), the pin count must equal rows x cols, GND and NC may repeat while any D/A name appears at most once, if any header lists pins every `[[pins]]` name must appear in exactly one header, and headers with empty `pins` (ICSP) are not checked. An empty `pins` list is allowed only when `"pins"` is in `unverified`.
