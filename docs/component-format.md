# Component format

Each component is a folder `components/<name>/` holding a `component.toml`
(and optionally an `icon.svg`). The folder name must equal `component.name`.
Unknown fields are rejected, so typos are caught. Folders without a
`component.toml` are silently skipped.
Loader: `ComponentLibrary::scan(dir)` (all-or-nothing) or `scan_lenient(dir)`
(good components load, bad ones are reported with their file path).

## Sections
- `[component]`: `name` (unique, equal to the folder name), `display_name`,
  `category`, `description` (optional), `version`. `version` is the component's
  revision (bump it when the definition changes). The file format is versioned
  separately; a `format` key will be added when needed.
- `[[pins]]`: `name` (unique), `x_mm`, `y_mm`: offset from the component origin,
  normally multiples of the 2.54 mm grid. Pins off that grid are legal, but they
  will not snap to breadboard holes.
- `[footprint]`: `width_mm`, `height_mm`, optional `svg` (file in the folder;
  absolute paths, `..` and symlinks leading outside the folder are rejected).
- `[behavior]`: `type` plus parameters, see below.

## Behaviors
| type | pins | parameters |
|------|------|------------|
| `resistor` | 2 | `resistance_ohm` > 0, at most 1e12 |
| `led` | `anode`, `cathode` | `color` (red, green, yellow, blue, white), `forward_voltage_v` 0.5..=5.0 (default by color), `max_current_ma` (20, at most 10000), `series_resistance_ohm` (1, at most 1e6) |
| `pushbutton` | `a1`, `a2`, `b1`, `b2` | `normally_open` (true), `bounce_ms` 0..=1000 (0) |
| `potentiometer` | `a`, `wiper`, `b` | `resistance_ohm` > 0, at most 1e12. Wiper position 0..1 (default 0.5): a-wiper is position x R, wiper-b is (1-position) x R |
| `jumper` | 2 | none (0 ohm) |
| `custom` | any | reserved for scripting, rejected: "not supported yet" |

LED default forward voltages: red 2.0 V, yellow 2.1 V, green 2.2 V, blue 3.0 V,
white 3.0 V. The pushbutton joins a1-a2 and b1-b2 permanently; pressing connects
side a to side b.

## Worked example
```toml
[component]
name = "resistor"
display_name = "Resistor"
category = "passive"
version = "1.0"

[[pins]]
name = "a"
x_mm = 0.0
y_mm = 0.0

[[pins]]
name = "b"
x_mm = 10.16
y_mm = 0.0

[footprint]
width_mm = 12.7
height_mm = 2.54

[behavior]
type = "resistor"
resistance_ohm = 220.0
```

## Editing a resistor value
Open `components/resistor/component.toml`, change `resistance_ohm` (for example
to `10000.0` for 10 kOhm), save, restart Pinboard. To keep the original, copy
the folder, rename the folder and `name`, then edit the copy.
