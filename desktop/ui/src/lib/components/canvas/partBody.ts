// Single source of truth for a part's body box in its local frame (mm, pin 0 at the origin,
// before rotation). PartArt draws exactly this box and `partGeom` hit-tests exactly this box,
// so art, selection hitbox and footprint cannot drift apart. Size comes from component.toml
// `[footprint]`; only the placement of the box relative to the pins is decided here, per behavior.
import type { ComponentDef } from '../../circuit/types';

export interface LocalBody {
  /** Box centre relative to pin 0. */
  cx: number;
  cy: number;
  w: number;
  h: number;
}

/** Radius (mm) of the potentiometer knob: the grab region and the drawn knob ring. */
export const POT_KNOB_R = 3.3;
/** Drawn pin dot radius (mm). */
export const PIN_DOT_R = 0.62;

/** Pot body hangs below the pin row: its top edge sits 0.9 mm above the pins. */
const POT_TOP_MARGIN = 0.9;

export function localBody(def: ComponentDef): LocalBody {
  const p0 = def.pins[0];
  const xs = def.pins.map((p) => p.x_mm - p0.x_mm);
  const ys = def.pins.map((p) => p.y_mm - p0.y_mm);
  const w = def.footprint.width_mm;
  const h = def.footprint.height_mm;
  const cx = (Math.min(...xs) + Math.max(...xs)) / 2;
  let cy = (Math.min(...ys) + Math.max(...ys)) / 2;
  if (def.behavior.type === 'potentiometer') cy = Math.min(...ys) - POT_TOP_MARGIN + h / 2;
  return { cx, cy, w, h };
}

/** Pin hover/snap radius in mm: at least 1.27 mm and at least 10 px on screen at zoom `k` (px per mm). */
export const pinHitRadius = (k: number) => Math.max(1.27, 10 / k);
