# Project folder format

A project is a folder, like a VS Code workspace. Implemented in `engine/src/projectfolder.rs`.

```
Blink/
  Blink.pinboard     project file (JSON)
  schematic.json     Build-mode circuit (same JSON as the legacy single-file project)
  Blink.ino          optional main sketch (Arduino IDE rule)
  util.c util.h ...  user sources (.ino .c .h .cpp), subfolders allowed
  build/             generated output; ignored by source scan, add to VCS ignore
```

## `<Name>.pinboard`

| field | meaning |
|---|---|
| `format_version` | integer, currently 1. A newer value makes open fail with a clear error. |
| `name`, `description` | text; `name` is `[A-Za-z0-9_-]`, 1 to 63 chars, no leading `-`, no Windows reserved names. |
| `controller` | `uno` or `mega2560` |
| `simulation.speed` | simulation speed factor, 0.01 to 10 (other values make open fail) |
| `program_mode_enabled` | `true`/`false`, absent/null = user never asked |
| `created`, `modified` | Unix seconds |

## Behavior

- `ProjectFolder::create(parent, name, description, controller)`: folder must not exist.
- `open(path)`: accepts the folder or the `.pinboard` file. The single `.pinboard` file wins even if its name differs from the folder (copied or renamed folder); the stored name is repaired on the next `save()`. Zero or 2+ `.pinboard` files is an error naming the files.
- `rename(new_name)`: renames the `.pinboard` file and the folder, updates `name`.
- `list_sources()` re-scans disk on every call, skipping top-level `build/` and hidden dirs.
- `read_source` / `write_source`: relative paths only, source extensions only; `..`, absolute paths and symlink escapes are rejected.
- `sketch_dir()`: `Some(folder)` when `<folder name>.ino` exists. The toolchain compiles the whole folder, as the Arduino IDE does. `None` otherwise.
- `push_recent(list)` reuses `state::push_recent` with the `.pinboard` path.
- Legacy: `ProjectFolder::import_legacy(old_file, parent, name, controller)` converts an old single-file project; the old `Project::load/save` still works unchanged.

## Schematic: part placement (`schematic.json`)

Each entry of `components` is placed in exactly one of two ways:

| placement | JSON | meaning |
|---|---|---|
| breadboard (default) | `"origin": [breadboard_id, hole]` | pin 0 sits in `hole`; the other legs follow from the footprint and `rotation`. |
| ground (free-standing) | `"ground": {"x_mm": 25.4, "y_mm": 76.2}` (no `origin`) | pin 0 stands at that world position (mm); `rotation` (`R0`..`R270`) is the absolute rotation. The UI snaps to the 2.54 mm grid; the loader only needs finite numbers within +-100000 mm. |

A ground part has no holes: its pins are standalone nodes, connected only by wires (`{"Pin": {"component", "pin"}}` ends). Giving both `origin` and `ground`, neither, a non-numeric or out-of-range position, or unknown keys inside `ground` makes the load fail with an error naming the part (or the line of the bad value). Ground placement validity (grid snap, no overlap with the board, breadboards or other free parts) is enforced by the UI only: the engine does not validate it on load, so overlapping ground parts load fine.

Compatibility: `format_version` stays 1. Files without ground parts are written exactly as before (no `ground` key, `origin` always present), so old files load and save byte-identically. An older build cannot read a file that contains ground parts.

Which parts may stand on the ground is declared in `component.toml`: `[component] mount = "breadboard" | "free" | "any"` (default `breadboard`). `free` = ground only (batteries, bench supply); `any` = holes or ground (servo, motor, HC-SR04, keypad, joystick, encoder, active buzzer).
