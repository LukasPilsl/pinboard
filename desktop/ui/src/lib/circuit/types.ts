// Shapes shared by api.ts (Tauri commands / browser mocks), the store and the canvas.
// Hole ids: strip `a5`, rail `T+0` (see src-tauri/src/circuit_cmds.rs).

export interface LayoutHole {
  id: string;
  /** Cell position (unrotated, relative to the breadboard origin). mm = cell * pitch_mm. */
  x: number;
  y: number;
  /** Holes with equal `net` are connected. */
  net: string;
}
export interface Layout {
  preset: string;
  name: string;
  rows: number;
  rail_len: number;
  rails_split: boolean;
  w: number;
  h: number;
  pitch_mm: number;
  holes: LayoutHole[];
}
export interface PresetInfo {
  id: string;
  name: string;
  points: number;
}

export type Mount = 'breadboard' | 'free' | 'any';

export interface ComponentPinDef {
  name: string;
  x_mm: number;
  y_mm: number;
}
export interface ComponentDef {
  name: string;
  display_name: string;
  category: string;
  description: string;
  /** Not listed in the palette (`hidden = true` in `[component]`). */
  hidden?: boolean;
  /** Where the part may be mounted (`mount` in `[component]`): breadboard holes only (default), the ground only, or both. */
  mount?: Mount;
  pins: ComponentPinDef[];
  footprint: { width_mm: number; height_mm: number };
  /** `[behavior]` table: type, resistance_ohm, color, ... */
  behavior: { type: string; [k: string]: any };
}

/** A placed breadboard: origin in grid cells, clockwise quarter turns. */
export interface BB {
  id: number;
  preset: string;
  x: number;
  y: number;
  rot: number;
}
/** Free-standing placement: world mm of pin 0 (a multiple of 2.54 once snapped). */
export interface GroundPos {
  x: number;
  y: number;
}
/**
 * A part on a breadboard: hole under pin 0 (breadboard frame), rotation inside that frame.
 * A free-standing part (on the canvas ground) has `ground` set, `bb` -1 and `hole` ''; its `rot` is
 * the absolute rotation in clockwise quarter turns.
 */
export interface Part {
  id: string;
  component: string;
  bb: number;
  hole: string;
  rot: number;
  ground?: GroundPos;
  props: { resistance_ohm?: number; color?: string };
}

export interface Diagnostic {
  severity: 'error' | 'warning';
  part: string | null;
  breadboard: number | null;
  message: string;
  /** Hole ids to highlight. */
  holes: string[];
}
export interface PlacementResult {
  ok: boolean;
  holes: string[];
  error: string | null;
  warnings: Diagnostic[];
}
export interface CheckResult {
  ok: boolean;
  diagnostics: Diagnostic[];
}
/** What a wire end is plugged into. Ending on another wire's end plugs into the pin/hole it sits on. */
export type WireEnd =
  | { kind: 'board'; pin: string; /** Unique physical pin (`header#index`); several pins can share a name (GND). */ slot?: string }
  | { kind: 'hole'; bb: number; hole: string }
  | { kind: 'part'; part: string; pin: string };
/** Core `Node` JSON (serde externally tagged), see core/src/circuit/netlist.rs. */
export type CoreNode =
  | { BoardPin: string }
  | { Hole: { breadboard: number; hole: unknown } }
  | { Pin: { component: string; pin: string } };
export type WireColorName = 'red' | 'orange' | 'yellow' | 'green' | 'blue' | 'purple' | 'white' | 'black';
export interface Wire {
  id: string;
  a: WireEnd;
  b: WireEnd;
  color: WireColorName;
  /** True once the user picked the colour (otherwise it follows the net hint). */
  colorSet?: boolean;
  /** Waypoints (world mm) between the ends. Empty = automatic Z route. */
  via: [number, number][];
  /** User-dragged middle segment of the automatic route. */
  mid: { axis: 'x' | 'y'; v: number } | null;
}
export interface CircuitSpec {
  board: string;
  breadboards: { id: number; preset: string; x: number; y: number; rotation: number }[];
  parts: { id: string; component: string; bb: number; hole: string; rotation: number; ground?: boolean }[];
  wires: { a: CoreNode; b: CoreNode }[];
}
export interface PlacementReq {
  preset: string;
  component: string;
  anchor: string;
  rotation: number;
  occupied: string[];
}
