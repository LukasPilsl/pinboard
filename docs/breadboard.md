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

## Several breadboards

A circuit holds N breadboards. Each is a `BreadboardSpec { id, preset, origin_cell, rotation }`:
`id` is a `BreadboardId(u32)`, unique per circuit; `Node::Hole { breadboard, hole }`, legs and
`PlacedComponent::holes` carry the id value (`id.index()`) as `breadboard`. Strips and rails are
joined per breadboard, so `a1` on breadboard 0 and `a1` on breadboard 1 are different nets until a
wire joins them. A wire endpoint is a hole of any breadboard or a board header pin.

Presets (`BreadboardPreset::all()`, for the palette): `Full` "Breadboard 830" (63 x 10 + 4 x 50),
`Half` "Breadboard 400" (30 x 10 + 4 x 25), `FullSplit` "Breadboard 830 (split rails)", `Mini`
"Breadboard 170" (17 rows x 10 = 170 tie points, no rails: the common mini board), plus
`Custom { name, rows, rail_len, rails_split }`.

Placement: `origin_cell` is the top-left cell, `rotation` is clockwise quarter turns (taken mod 4; odd
turns swap width and height). `Breadboard::hole_mm_at(origin, quarter_turns, hole)` gives the hole
position in mm on the workspace (`hole_cell_rot` in cells); unknown holes return `None`.
`Workspace::place_spec` / `check_spec(spec, ignore)` refuse overlap with the board or another
breadboard (touching is fine); `ignore` lets a breadboard being dragged skip itself.

Rule for parts: all legs of one part must be on the same breadboard
(`CircuitError::LegsOnDifferentBreadboards`), except the `jumper` component type, which may bridge
breadboards. Use wires to link breadboards.

Migration: old specs have `breadboards: [ { name, rows, rail_len, rails_split } ]` and holes that
address a breadboard by list index. They still deserialize (`NetlistSpec` and `CircuitSpec`): each
bare entry becomes a `BreadboardSpec` with `id = index`, matching preset (or `Custom`), origin
(0, 0) and no rotation, so existing hole addresses stay valid. `CircuitSpec::single_breadboard` and
`Netlist::add_breadboard(Breadboard)` remain as conveniences.
