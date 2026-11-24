# Board art: attribution and license

`boards/uno/art.json` and `boards/mega2560/art.json` (and the SVG previews in `tools/board-art/preview/`)
are derived works. They are generated from the official Arduino Eagle design files:

| Art file | Source design | Author |
|----------|---------------|--------|
| `boards/uno/art.json` | `UNO-TH_Rev3e.brd` (Arduino UNO Rev3, A000066, `A000066-cad-files.zip`) | Arduino (arduino.cc) |
| `boards/mega2560/art.json` | `MEGA2560_Rev3e.brd` (Arduino Mega 2560 Rev3, A000067, `A000067-cad-files.zip`) | Arduino (arduino.cc) |

## License finding

Both zips contain a `License.txt` with this exact text:

> This project's hardware is licensed under the Creative Commons Attribution-ShareAlike 4.0 International
> License. To view a copy of this license, visit https://creativecommons.org/licenses/by-sa/4.0/deed.en

(Checked 2026-11-23 against `reference/arduino/uno/A000066-cad-files.zip` and
`reference/arduino/mega2560/A000067-cad-files.zip`.) Arduino publishes the Rev3 hardware design files under
CC BY-SA 4.0: https://docs.arduino.cc/hardware/uno-rev3/ and https://docs.arduino.cc/hardware/mega-2560/.
The website itself was not fetched in this session; the license text shipped inside the design archives is the
primary evidence.

CC BY-SA 4.0 permits redistribution and adaptation, including commercial use, with attribution and under the
same license (ShareAlike). Full text: https://creativecommons.org/licenses/by-sa/4.0/legalcode

## What this means for Pinboard

- The generated art files are adaptations (simplified, re-projected, Y-flipped, copper traces dropped) of the
  Arduino designs. They are licensed CC BY-SA 4.0 and credit Arduino as the original author. Each file records
  this in its `source` field.
- Changes made: outline, mounting holes, silkscreen, through-hole pads and component bodies only; geometry
  rounded to 0.001 mm; component bodies are bounding boxes colored by part kind.
- ShareAlike applies to the art files and adaptations of them, not to Pinboard's source code. The generator
  (`tools/board-art`, MIT OR Apache-2.0) and the loader (`core/src/art.rs`) are code, not design files. The
  desktop app (pinboard-desktop, desktop/src-tauri; GPL-3.0) renders the art as data. If distribution of the art inside a binary is judged a collective
  work, the CC BY-SA files stay separately identified here.
- Arduino and the Arduino logo are trademarks of Arduino. The art may not suggest endorsement by Arduino.
