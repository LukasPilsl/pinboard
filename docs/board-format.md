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
entries are known paths. An empty `pins` list is allowed only when `"pins"` is in `unverified`.
