# Adding a component

This guide walks through adding a part to Pinboard. The format reference is
[component-format.md](component-format.md). Read it for every field and the validation rules.

A component is a folder in `components/` with a `component.toml` file. The folder name must equal
`component.name`. The core library loads every folder it finds, and the desktop app shows a part
in the palette only when it is also listed in the app. The steps below cover both.

## What you can add without code

| You want | Do this |
|----------|---------|
| A new variant of a built-in part (another LED colour, a different resistor value, a stronger LED) | Copy a folder, change the TOML values. Then register it (step 5). |
| A new part that behaves like one of the four built-in types (`resistor`, `led`, `pushbutton`, `jumper`) | Write the TOML. Then register it. |
| A part with new electrical behavior (a capacitor, a potentiometer, a sensor) | Needs code in `core/src/circuit/` first. The `custom` type is reserved and rejected for now. |

## Worked example: a blue LED

This tutorial adds `components/example-blue-led/`. A finished copy lives in
`docs/examples/example-blue-led/`, outside `components/`, so the palette does not show it.

The example is one LED with a different colour. Pinboard's behaviors take two pins for an LED
(`anode`, `cathode`), so a bar of three LEDs is three folders, or a new behavior type. The blue LED
is the smallest useful part.

### 1. Create the folder

```sh
cp -r docs/examples/example-blue-led components/
```

The folder name, `example-blue-led`, must match `name` below. Use lowercase letters, digits and
hyphens.

### 2. Write `component.toml`

```toml
[component]
name = "example-blue-led"
display_name = "Blue LED (example)"
category = "output"
description = "Example component for the component guide. A blue LED with a 3.0 V default forward voltage. Not a real part."
version = "1.0"

[[pins]]
name = "anode"
x_mm = 0.0
y_mm = 0.0

[[pins]]
name = "cathode"
x_mm = 2.54
y_mm = 0.0

[footprint]
width_mm = 5.08
height_mm = 5.08

[behavior]
type = "led"
color = "blue"
max_current_ma = 20.0
series_resistance_ohm = 1.0
```

What each part means:

- `[component]`: `display_name` is the palette label. `category` groups it in the palette.
  the hint shown in the palette is the first sentence of the description (up to the first dot), so keep that sentence short.
- `[[pins]]`: pin positions are offsets from the component origin, in millimetres. Multiples of
  2.54 mm (0.1 in) snap to breadboard holes. Two `x_mm` values 2.54 mm apart put the legs in
  adjacent columns.
- `[footprint]`: the drawn size. Pinboard draws LEDs, resistors and pushbuttons itself from the pin
  positions and this size, so you do not need an `icon.svg` for the palette.
- `[behavior]`: `type = "led"` with `color` (`red`, `green`, `yellow`, `blue`, `white`). The forward
  voltage defaults from the colour; blue defaults to 3.0 V. `max_current_ma` sets full brightness.
  `series_resistance_ohm` is the LED's internal resistance.

Unknown keys are errors, so a typo such as `colour` fails the load with the file path and the
field name.

### 3. Check that the library accepts it

```sh
cargo test -p pinboard-core --test circuit_component
```

The test `shipped_components_load` scans `components/`, so it fails until the count and the names
it checks are right. Update it when you add a folder: `core/tests/circuit_component.rs` asserts
`lib.len() == 5` and lists the names. Use the same name list in step 5.

### 4. Try the validation

Change one value and run the test again. For example, set `color = "purple"`. The loader reports
`unknown variant` together with the file path. Set it back to `blue`. The desktop app embeds these
files at build time (`COMPONENT_TOMLS`). A broken file shows up as a panic `bundled component.toml
is valid` after you rebuild, so run the test before you build the app.

### 5. Register it in the palette

The desktop app does not scan `components/` for its palette. It uses a list compiled into the
binary, so a new folder is invisible to the UI until you add it there. The list is in
`desktop/src-tauri/src/circuit_cmds.rs`:

```rust
const COMPONENT_TOMLS: [&str; 5] = [
    include_str!("../../../components/example-blue-led/component.toml"),
    include_str!("../../../components/jumper/component.toml"),
    include_str!("../../../components/led/component.toml"),
    include_str!("../../../components/pushbutton/component.toml"),
    include_str!("../../../components/resistor/component.toml"),
];
```

Add one `include_str!` line for your folder, and change the array length (`[&str; 5]`) to match.
`include_str!` embeds the file at compile time. Changing the TOML requires a rebuild.

The test `library_lists_components_and_matches_folder` in the same file guards this list. It checks
that the names returned by `component_library()` are exactly the expected list, and that the number
of folders in `components/` equals the number of entries. When you add a folder, update both:

```rust
assert_eq!(names, ["example-blue-led", "jumper", "led", "pushbutton", "resistor"]);
```

The list is sorted by name, because the library stores parts in a sorted map.

Two more notes:

- The palette shows every entry except `jumper`, which the UI hides because wires are a tool.
  There is no flag to hide a part from the palette. That is why the example is labelled
  "(example)" in its display name. If you add a real part, leave that suffix out.
- In browser mode (`npm run dev` without Tauri), the UI reads `components/*/component.toml`
  directly with a glob, so it needs no list change.

### 6. Run it in the app

```sh
cd desktop/ui
npm run tauri dev
```

Open a project, find "Blue LED (example)" in the Output group of the palette, and place it on the
breadboard. To test it, wire D13, a 220 ohm resistor, this LED and GND, as the Blink template does.
Load the Blink program from the Templates menu, press Run, and lower the speed to see the LED
blink (see `docs/desktop-ui.md`). The LED's brightness follows the simulated current.

### 7. Run the tests

```sh
cargo test --workspace
cd desktop/ui && npm test
```

Both must pass before you open a PR. For a component change, also run `npm run shots` and check
the palette screenshot in `desktop/ui/shots/`.

## Checklist

- [ ] Folder name equals `component.name`, lowercase, hyphens allowed.
- [ ] `[[pins]]` has exactly the number of pins the behavior needs (2 for `led`, `resistor`, `jumper`; `a1`, `a2`, `b1`, `b2` for `pushbutton`).
- [ ] Pin names match the behavior (`anode` and `cathode` for LEDs).
- [ ] `cargo test -p pinboard-core --test circuit_component` passes, and the count in the test is updated.
- [ ] The `COMPONENT_TOMLS` array and the `library_lists_components_and_matches_folder` test are updated, if the part should appear in the palette.
- [ ] The palette hint (first sentence of `description`) reads well.
- [ ] Data values that come from a datasheet name the source in `description` or in a PR note.

## Limits

- Behaviors are fixed by type. A part that needs its own electrical model needs core code.
- Pin positions off the 2.54 mm grid are legal, but they do not snap to breadboard holes.
- Footprint art beyond the drawn size is not supported. The `svg` field in `[footprint]` is
  accepted by the loader, but the palette does not draw it yet.
