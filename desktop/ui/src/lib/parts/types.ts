// Contract between a part's art module (src/lib/parts/<id>.svelte) and the shell (PartArt, Canvas,
// ComponentsPanel, partBody). A module is found by file name: `<component name>.svelte`, else
// `<behavior type>.svelte`, else `Fallback.svelte`. See docs/component-catalog.md section 1.
import type { Component } from 'svelte';
import type { ComponentDef } from '../circuit/types';
import type { LocalBody } from '../components/canvas/partBody';

/**
 * How the pointer drives an input.
 * - `drag-angle`: grab, then drag right/up to raise, left/down to lower (rotary knob). Works any time.
 * - `drag-linear`: grab, then drag horizontally (slider). Works any time.
 * - `press`: momentary, `max` while the pointer is down, `min` on release. Only while the simulation runs.
 * - `toggle`: each click flips between `min` and `max`. Only while the simulation runs.
 * - `step`: each click advances by `step` (default 1), wrapping from `max` to `min`. Only while running.
 */
export type Gesture = 'drag-angle' | 'drag-linear' | 'press' | 'toggle' | 'step';

export interface InputDef {
  /** Engine input name (`PartModel::inputs`), sent with `sim_set_part_input`. */
  name: string;
  /** Accessible name of the inspector widget, e.g. "Potentiometer position". */
  label: string;
  min: number;
  max: number;
  /** Value shown before the simulation reports one; must match the core default. */
  default: number;
  gesture: Gesture;
  /** Increment for `step`, and the inspector slider step (default 1% of the range). */
  step?: number;
  /** Grab region: a circle of radius `r` mm around the body centre. Absent: the whole body. */
  grab?: { r: number };
  /** Text for the drag tip and inspector, e.g. "2.50 V (50%)". Default: two decimals. */
  format?: (v: number) => string;
}

export interface PartMeta {
  /** Palette icon (a lucide component). Absent: the category icon. */
  icon?: Component<any>;
  /** Interactive inputs, driven by the generic gesture engine in Canvas. */
  inputs?: InputDef[];
  /** The art draws a glow behind the body: it is rendered once more with `layer: 'halo'`. */
  halo?: boolean;
  /**
   * Where the hit box sits relative to the pins. `pins` (default): centred on the pin box.
   * `below`: hangs below the pin row, its top edge `margin` mm above the pins.
   * Size always comes from `[footprint]`.
   */
  body?: { anchor: 'pins' | 'below'; margin?: number };
}

/** Props every art module receives. Coordinates are mm in the footprint frame, pin 0 at the origin. */
export interface ArtProps {
  def: ComponentDef;
  /** Pin positions relative to pin 0. */
  pins: { name: string; x: number; y: number }[];
  /** The body box (art, hit box and footprint are this one box). */
  body: LocalBody;
  /** Per-instance `[behavior]` overrides (resistance_ohm, color, ...). */
  props: Record<string, any>;
  /** Current input values by name (defaults filled in). */
  inputs: Record<string, number>;
  /** Simulation outputs by name; `brightness` 0..1 for LEDs. */
  outputs: Record<string, number>;
  id?: string;
  layer: 'halo' | 'body';
}

/** A compiled `.svelte` art module: default export is the art, `part` (module script) the metadata. */
export interface PartModule {
  default: Component<ArtProps>;
  part?: PartMeta;
}
