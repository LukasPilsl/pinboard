# Breadboard model

Module: `pinboard_core::circuit` (GUI-free).

## Presets

| Preset | Rows | Rail holes | Points |
|--------|------|-----------|--------|
| `Breadboard::full()` | 63 | 4 rails x 50 | 63*10 + 4*50 = 830 |
| `Breadboard::half()` | 30 | 4 rails x 25 | 30*10 + 4*25 = 400 |
| `Breadboard::full_split()` | 63 | 4 rails x 50, split | 830 |

`Breadboard::custom(name, rows, rail_len, rails_split)` builds any size.

## Connectivity

- Strip: per numbered row, holes a-e are one net and f-j are another. The
  centre gap separates e from f.
- Rails: two per side (Plus and Minus; top and bottom). A rail is continuous,
  or with `rails_split = true` split into two halves (first half = indices
  below ceil(len/2)). Real boards differ, so this is a preset flag.
- Addressing: `Hole::strip('a', 1)` (row is 1-based) and
  `Hole::rail(side, polarity, index)` (0-based).

## Geometry

Pitch 2.54 mm. Rows run along x, letters along y. Top to bottom: top Plus
rail (y=0), top Minus (1), strip a-e (3-7), centre gap (8-9), f-j (10-14),
bottom Minus (16), bottom Plus (17). Height is 18 cells, width is
max(rows, rail_len)+1. Rails are centred on the rows. `hole_mm` gives mm
relative to the breadboard origin.

## Netlist

`Netlist` is a union-find over holes, board pins and component pins. Sources:
strips and rails, jumper wires (`add_wire`), component legs (`insert_leg`,
one leg per hole, one leg per pin). `nets()` lists all nets (including
single-node ones) ordered by smallest member, so ids are stable for a given
circuit. `NetlistSpec` is the serde-friendly description (`build()` rebuilds).
Board pins are registered by name; equal names share one node (all GND pins
are one net). `named_net("GND")` and `power_names()` use GND, 5V, 3V3, VIN.
Components plug in through the `Pinned` trait.

## Grid

`snap(x_mm, y_mm)` rounds to the nearest cell; exact half pitch rounds away
from zero. `Workspace` places the board (`place_board`) and breadboards
(`place_breadboard`); interiors may not overlap, touching edges are fine
(a Uno/Mega beside a breadboard). Non-finite or huge coordinates return errors.

## Open question

`boards/*/board.toml` headers list only name, position, rows, cols; they have
no per-pin names, so GND/5V/3V3/VIN are not present. `board_pin_names` falls
back to `"<HEADER>.<index>"`. Header `pins` lists need to be added for named
power nets.
