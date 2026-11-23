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
