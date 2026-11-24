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
/** A part on a breadboard: hole under pin 0 (breadboard frame), rotation inside that frame. */
export interface Part {
  id: string;
  component: string;
  bb: number;
  hole: string;
  rot: number;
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
export interface CircuitSpec {
  board: string;
  breadboards: { id: number; preset: string; x: number; y: number; rotation: number }[];
  parts: { id: string; component: string; bb: number; hole: string; rotation: number }[];
}
export interface PlacementReq {
  preset: string;
  component: string;
  anchor: string;
  rotation: number;
  occupied: string[];
}
