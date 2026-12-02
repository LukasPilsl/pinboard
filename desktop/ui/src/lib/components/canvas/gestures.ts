// Generic pointer gestures for part inputs, driven by the descriptors in a part's module
// (`part.inputs`, see src/lib/parts/types.ts). Canvas only calls these; it knows no part types.
import type { InputDef } from '../../parts/types';

/** Gestures that need a running simulation (they act on a live circuit, not on a setting). */
export const LIVE_ONLY = new Set(['press', 'toggle', 'step']);

/** Pixels of drag that sweep an input across its whole range. */
const PX_PER_RANGE = 150;

/** The input whose gesture the pointer grabs at world point (wx, wy), or null (then the part is moved). */
export function pickInput(inputs: InputDef[] | undefined, centre: [number, number], wx: number, wy: number, running: boolean): InputDef | null {
  for (const i of inputs ?? []) {
    if (LIVE_ONLY.has(i.gesture) && !running) continue;
    if (i.grab && Math.hypot(wx - centre[0], wy - centre[1]) > i.grab.r) continue;
    return i;
  }
  return null;
}

export const clampInput = (i: InputDef, v: number) => Math.min(i.max, Math.max(i.min, v));

/** New value while dragging: `v0` plus the pointer travel (px) scaled to the input's range. */
export function dragValue(i: InputDef, v0: number, dx: number, dy: number): number {
  const travel = i.gesture === 'drag-linear' ? dx : dx - dy;
  return clampInput(i, v0 + (travel / PX_PER_RANGE) * (i.max - i.min));
}

/** Value after a click on a `toggle` or `step` input. */
export function clickValue(i: InputDef, v: number): number {
  if (i.gesture === 'toggle') return v >= (i.min + i.max) / 2 ? i.min : i.max;
  const next = v + (i.step ?? 1);
  return next > i.max + 1e-9 ? i.min : next;
}

export const formatInput = (i: InputDef, v: number) => (i.format ? i.format(v) : v.toFixed(2));
