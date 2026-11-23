# board-art

Generates `boards/<board>/art.json` (the `pinboard_core::art::BoardArt` model) from the official Arduino
Eagle `.brd` files. Source designs are CC BY-SA 4.0, see `/NOTICE-art.md`.

```
cargo run -p board-art -- uno
cargo run -p board-art -- mega2560 --svg tools/board-art/preview/mega2560.svg
cargo run -p board-art -- uno path/to/A000066-cad-files.zip      # zip (needs system `unzip`) or a directory
```

Arguments: `<uno|mega2560> [input] [--out art.json] [--svg preview.svg]`. Without `input` it reads the gitignored
`reference/arduino/<board>/cad-files` folder. No dependencies besides `pinboard-core` (own tiny XML reader).

What is kept: board outline (arcs flattened), mounting holes, silkscreen wires/circles/text (Eagle layers 21 and
25), through-hole pads, and one body per element taken from the package outline (layers 21 and 51), colored by
part kind (`classify` in `src/lib.rs`: ATmega/TQFP/DIL = MCU, PN61729 = USB-B, POWERSUPPLY = DC jack, TS42 = reset
button, QS/RESONATOR = crystal, `led` library = LED, 1X../2X.. = header). Dropped: copper traces, vias, SMD pads,
fiducials, test points, bottom-side parts, text anchored off the board.

Coordinates: Eagle is Y-up; the output is Y-down (`y = height - y_eagle`), origin top-left, rounded to 0.001 mm.
Output is deterministic (`cargo test -p board-art` regenerates and compares with the committed files when the
reference folder is present; set `PINBOARD_REFERENCE=<path to reference>` if it lives elsewhere).

`preview/uno.svg` and `preview/mega2560.svg` open in any browser to judge the result.
