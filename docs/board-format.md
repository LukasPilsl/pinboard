# Board file format

`boards/<name>/board.toml`, loaded by `pinboard_core::board::Board::load`. Unknown keys are rejected.

Top level: `name`, `mcu`, `digital_pins` (count, D0..), `analog_pins` (count), optional `clock_hz`, `uarts`,
`unverified` (list of dotted field paths with fewer than two sources, e.g. `["memory.flash_bytes", "pins"]`).

Tables (all optional until data entry):
- `[voltages]`: `operating_v`, `vin_recommended_min_v`, `vin_recommended_max_v`, `vin_limit_min_v`, `vin_limit_max_v`
- `[memory]`: `flash_bytes`, `sram_bytes`, `eeprom_bytes`
- `[current]`: `per_pin_ma`, `total_ma` (optional), `3v3_ma`
- `[layout]`: `width_mm`, `height_mm`, `[[layout.headers]]` with `name`, `x_mm`, `y_mm`, optional `rows`, `cols`, `pins`

`[[pins]]` entries: `name` ("D13", "A0"), `digital` (index; analog pins continue after the digital ones), `port` ("B"),
`bit` (5), optional `pwm = { timer = 0, channel = "A" }`, `analog` (channel), `uart = { n = 0, role = "rx" }`,
`spi` (e.g. "sck"), `i2c` ("sda"/"scl"), `ext_interrupt` (n).

Validation (`Board::validate`, run by the loader): no duplicate names, digital indexes or port/bit pairs; digital pin
count equals `digital_pins`; analog pin count equals `analog_pins`; analog channel n sits at digital index
`digital_pins + n` (Uno A0-A5 = 14-19, Mega A0-A15 = 54-69). An empty `pins` list is allowed only when `"pins"` is in `unverified`.
