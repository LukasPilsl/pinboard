// Breadboard and part geometry in world mm (y down, the frame of art.json). Ports the layout rules of
// engine/src/placement.rs and core's breadboard model; the hole data itself comes from the
// `breadboard_layout` command (never re-derived here).
import type { BB, ComponentDef, Layout, LayoutHole, Mount, Part } from './types';
import { localBody } from '../components/canvas/partBody';

export const PITCH = 2.54;
export type Layouts = Record<string, Layout>;

interface Index {
  byId: Map<string, LayoutHole>;
  byCell: Map<string, LayoutHole>;
}
const cache = new WeakMap<Layout, Index>();
export function index(l: Layout): Index {
  let i = cache.get(l);
  if (!i) {
    i = { byId: new Map(l.holes.map((h) => [h.id, h])), byCell: new Map(l.holes.map((h) => [`${h.x},${h.y}`, h])) };
    cache.set(l, i);
  }
  return i;
}
export const holeById = (l: Layout, id: string) => index(l).byId.get(id);
export const holeAtCell = (l: Layout, x: number, y: number) => index(l).byCell.get(`${x},${y}`);

/** Cell after rotating `q` clockwise quarter turns inside the (w x h) box (core: hole_cell_rot). */
export function rotCell(x: number, y: number, w: number, h: number, q: number): [number, number] {
  switch (((q % 4) + 4) % 4) {
    case 1:
      return [h - 1 - y, x];
    case 2:
      return [w - 1 - x, h - 1 - y];
    case 3:
      return [y, w - 1 - x];
    default:
      return [x, y];
  }
}
/** Size in cells after rotation. */
export const sizeCells = (l: Layout, q: number): [number, number] => (q % 2 ? [l.h, l.w] : [l.w, l.h]);

/** Hole centre in world mm. */
export function holeWorld(bb: BB, l: Layout, hole: LayoutHole): [number, number] {
  const [cx, cy] = rotCell(hole.x, hole.y, l.w, l.h, bb.rot);
  return [(bb.x + cx) * PITCH, (bb.y + cy) * PITCH];
}

/** Rotate a vector by `q` clockwise quarter turns on screen (y down). Engine: rotate(). */
export function rotVec(x: number, y: number, q: number): [number, number] {
  switch (((q % 4) + 4) % 4) {
    case 1:
      return [-y, x];
    case 2:
      return [-x, -y];
    case 3:
      return [y, -x];
    default:
      return [x, y];
  }
}

/** Leg offsets in cells relative to pin 0 (engine: pin_offsets_cells). */
export function legOffsets(def: ComponentDef, q: number): [number, number][] {
  const p0 = def.pins[0];
  return def.pins.map((p) => {
    const [x, y] = rotVec(p.x_mm - p0.x_mm, p.y_mm - p0.y_mm, q);
    return [Math.round(x / PITCH), Math.round(y / PITCH)];
  });
}

export type LegResult = { holes: LayoutHole[] } | { error: string };

/** Hole under each leg when pin 0 sits on `anchor` (engine: leg_holes). */
export function legHoles(l: Layout, def: ComponentDef, anchor: string, q: number): LegResult {
  const a = holeById(l, anchor);
  if (!a || !def.pins.length) return { error: 'no hole under the cursor' };
  const holes: LayoutHole[] = [];
  const offs = legOffsets(def, q);
  for (let i = 0; i < offs.length; i++) {
    const h = holeAtCell(l, a.x + offs[i][0], a.y + offs[i][1]);
    if (!h) return { error: `pin ${i + 1} is off the breadboard` };
    holes.push(h);
  }
  return { holes };
}

/** Core: Breadboard::hole_at_cell is the inverse of hole_cell; kept as lookups above. */

// ---- placement validation (mirrors circuit_cmds::placement_check; the command is authoritative) ----

export interface Placement {
  ok: boolean;
  holes: string[];
  error: string | null;
  /** Same message as the backend ("LED legs share a strip (row 3 a-e)..."). */
  warning: string | null;
  /** Hole ids of the shared strip, for highlighting. */
  strip: string[];
}

export function stripLabel(l: Layout, h: LayoutHole): string {
  const m = /^s(\d+)([lu])$/.exec(h.net);
  if (m) return `row ${m[1]} ${m[2] === 'u' ? 'f-j' : 'a-e'}`;
  return `${h.id[0] === 'T' ? 'top' : 'bottom'} ${h.id[1]} rail`;
}

export function checkPlacement(
  l: Layout,
  def: ComponentDef,
  anchor: string,
  q: number,
  occupied: ReadonlySet<string>,
): Placement {
  const r = legHoles(l, def, anchor, q);
  if ('error' in r) return { ok: false, holes: [], error: r.error, warning: null, strip: [] };
  const holes = r.holes;
  let error: string | null = null;
  holes.forEach((h, i) => {
    if (error) return;
    if (holes.findIndex((o) => o.id === h.id) !== i) error = `pin ${i + 1} hits a hole used by itself`;
    else if (occupied.has(h.id)) error = `pin ${i + 1} hits a hole used by another part`;
  });
  let warning: string | null = null;
  let strip: string[] = [];
  if (holes.length === 2 && holes[0].id !== holes[1].id && holes[0].net === holes[1].net) {
    warning = `${def.display_name} legs share a strip (${stripLabel(l, holes[0])}); the part would be shorted out.`;
    strip = l.holes.filter((h) => h.net === holes[0].net).map((h) => h.id);
  }
  return { ok: !error, holes: holes.map((h) => h.id), error, warning, strip };
}

/**
 * Where a part goes when rotated one quarter turn (the Rotate button): same anchor first, then pivoting about
 * the span centre. Returns the new anchor hole id, or null when the app refuses ("no room to rotate").
 */
export function rotationTarget(l: Layout, def: ComponentDef, hole: string, rot: number, occupied: ReadonlySet<string>): { rot: number; hole: string } | null {
  const next = (rot + 1) % 4;
  const a = holeById(l, hole);
  const tries = [a];
  if (a) {
    const offs = legOffsets(def, rot);
    const far = offs[offs.length - 1];
    const nx = legOffsets(def, next);
    const nfar = nx[nx.length - 1];
    tries.push(holeAtCell(l, Math.round(a.x + far[0] / 2 - nfar[0] / 2), Math.round(a.y + far[1] / 2 - nfar[1] / 2)));
  }
  for (const t of tries) if (t && checkPlacement(l, def, t.id, next, occupied).ok) return { rot: next, hole: t.id };
  return null;
}

/** First hole where the part can be placed at `rot` on an empty breadboard (`prefer` ids are tried first), or null. */
export function firstFit(l: Layout, def: ComponentDef, rot: number, prefer: readonly string[] = []): string | null {
  const none: ReadonlySet<string> = new Set();
  for (const id of prefer) if (holeById(l, id) && checkPlacement(l, def, id, rot, none).ok) return id;
  for (const h of l.holes) if (checkPlacement(l, def, h.id, rot, none).ok) return h.id;
  return null;
}

// ---- breadboard placement on the workspace grid ----

export interface Rect {
  x0: number;
  y0: number;
  x1: number;
  y1: number;
}
export function bbRect(bb: BB, l: Layout): Rect {
  const [w, h] = sizeCells(l, bb.rot);
  return { x0: bb.x, y0: bb.y, x1: bb.x + w, y1: bb.y + h };
}
/** Touching is fine (core: Rect::overlaps). */
export const overlaps = (a: Rect, b: Rect) => a.x0 < b.x1 && b.x0 < a.x1 && a.y0 < b.y1 && b.y0 < a.y1;

/** The board in grid cells (rounded outwards), origin at world (0,0). */
export const boardRect = (wmm: number, hmm: number): Rect => ({
  x0: 0,
  y0: 0,
  x1: Math.ceil(wmm / PITCH),
  y1: Math.ceil(hmm / PITCH),
});

/** Whether `bb` fits: no overlap with the board or another breadboard (`ignore` = id being moved). */
export function bbFits(bb: BB, layouts: Layouts, others: BB[], board: Rect, ignore?: number): boolean {
  const r = bbRect(bb, layouts[bb.preset]);
  if (overlaps(r, board)) return false;
  return !others.some((o) => o.id !== ignore && overlaps(r, bbRect(o, layouts[o.preset])));
}

/** Nearest free origin for a breadboard of `preset`, scanning right of the board then down. */
export function freeSpot(preset: string, rot: number, layouts: Layouts, others: BB[], board: Rect, from?: [number, number]): [number, number] {
  const l = layouts[preset];
  const start: [number, number] = from ?? [board.x1 + 3, 0];
  for (let ring = 0; ring < 80; ring++) {
    for (let dy = -ring; dy <= ring; dy++) {
      for (let dx = -ring; dx <= ring; dx++) {
        if (Math.max(Math.abs(dx), Math.abs(dy)) !== ring) continue;
        const bb: BB = { id: -1, preset, rot, x: start[0] + dx * 2, y: start[1] + dy * 2 };
        if (bbFits(bb, layouts, others, board)) return [bb.x, bb.y];
      }
    }
  }
  void l;
  return start;
}

/** Origin (cells) that centres a breadboard on world point (wx, wy). */
export function originForCentre(wx: number, wy: number, preset: string, rot: number, layouts: Layouts): [number, number] {
  const [w, h] = sizeCells(layouts[preset], rot);
  return [Math.round(wx / PITCH - w / 2), Math.round(wy / PITCH - h / 2)];
}

/** Rotate a breadboard clockwise keeping its centre; returns the new pose. */
export function rotatedBB(bb: BB, l: Layout): BB {
  const [w, h] = sizeCells(l, bb.rot);
  const [w2, h2] = sizeCells(l, bb.rot + 1);
  return { ...bb, rot: (bb.rot + 1) % 4, x: Math.round(bb.x + w / 2 - w2 / 2), y: Math.round(bb.y + h / 2 - h2 / 2) };
}

/** Whether world point is inside the breadboard body (the rotated cell box). */
export function bbContains(bb: BB, l: Layout, wx: number, wy: number): boolean {
  const r = bbRect(bb, l);
  return wx >= r.x0 * PITCH && wx <= r.x1 * PITCH && wy >= r.y0 * PITCH && wy <= r.y1 * PITCH;
}

// ---- hole hit-testing ----

export interface HoleHit {
  bb: number;
  hole: string;
  x: number;
  y: number;
}
/** Nearest hole over all breadboards within `radius` mm (topmost/last board wins ties). */
export function nearestHole(bbs: BB[], layouts: Layouts, wx: number, wy: number, radius: number): HoleHit | null {
  let best: HoleHit | null = null;
  let bd = radius * radius;
  for (let i = bbs.length - 1; i >= 0; i--) {
    const bb = bbs[i];
    const l = layouts[bb.preset];
    const r = bbRect(bb, l);
    if (wx < r.x0 * PITCH - radius || wx > r.x1 * PITCH + radius || wy < r.y0 * PITCH - radius || wy > r.y1 * PITCH + radius) continue;
    // Invert the rotation to look up the few candidate cells instead of scanning every hole.
    const cx = Math.round(wx / PITCH) - bb.x;
    const cy = Math.round(wy / PITCH) - bb.y;
    for (let dy = -1; dy <= 1; dy++) {
      for (let dx = -1; dx <= 1; dx++) {
        const [gx, gy] = [cx + dx, cy + dy];
        const [lx, ly] = unrotCell(gx, gy, l.w, l.h, bb.rot);
        const h = holeAtCell(l, lx, ly);
        if (!h) continue;
        const [hx, hy] = holeWorld(bb, l, h);
        const d = (hx - wx) ** 2 + (hy - wy) ** 2;
        if (d <= bd) {
          bd = d;
          best = { bb: bb.id, hole: h.id, x: hx, y: hy };
        }
      }
    }
  }
  return best;
}

/** Inverse of rotCell (engine: nearest_hole_mm). */
export function unrotCell(gx: number, gy: number, w: number, h: number, q: number): [number, number] {
  switch (((q % 4) + 4) % 4) {
    case 1:
      return [gy, h - 1 - gx];
    case 2:
      return [w - 1 - gx, h - 1 - gy];
    case 3:
      return [w - 1 - gy, gx];
    default:
      return [gx, gy];
  }
}

// ---- parts ----

export interface PartPin {
  name: string;
  hole: string;
  x: number;
  y: number;
}
export interface PartGeom {
  pins: PartPin[];
  /** Pin 0 in world mm: the origin of the part's local frame. */
  origin: [number, number];
  /** Total clockwise quarter turns (part + breadboard). */
  turns: number;
  /** Body centre and half size in world mm. */
  centre: [number, number];
  half: [number, number];
}

/** Resolve a part to world geometry; null if its breadboard or a leg hole is missing. */
export function partGeom(part: Part, def: ComponentDef, bbs: BB[], layouts: Layouts): PartGeom | null {
  if (part.ground) return groundGeom(part.ground.x, part.ground.y, part.rot, def);
  const bb = bbs.find((b) => b.id === part.bb);
  if (!bb) return null;
  const l = layouts[bb.preset];
  const r = legHoles(l, def, part.hole, part.rot);
  if ('error' in r) return null;
  const pins = r.holes.map((h, i) => {
    const [x, y] = holeWorld(bb, l, h);
    return { name: def.pins[i].name, hole: h.id, x, y };
  });
  const turns = (part.rot + bb.rot) % 4;
  // Body box: the footprint at the body offset from partBody.ts, rotated with the part (no padding,
  // so the hit box is exactly the drawn body).
  const body = localBody(def);
  const [ox, oy] = rotVec(body.cx, body.cy, turns);
  const origin: [number, number] = [pins[0].x, pins[0].y];
  const odd = turns % 2 === 1;
  return {
    pins,
    origin,
    turns,
    centre: [origin[0] + ox, origin[1] + oy],
    half: [(odd ? body.h : body.w) / 2, (odd ? body.w : body.h) / 2],
  };
}

// ---- free-standing parts (on the canvas ground) ----

/** Ground grid: pins of parts sit on 2.54 mm multiples, so snapping pin 0 to this keeps every pin on a grid point. */
export const GROUND_GRID = PITCH;
/** Snap a world coordinate to the ground grid (never -0). */
export const snapGround = (v: number) => Math.round(v / GROUND_GRID) * GROUND_GRID + 0;
export const mountOf = (def: ComponentDef | undefined): Mount => def?.mount ?? 'breadboard';

/** World geometry of a free-standing part: pin 0 at (x, y), `rot` clockwise quarter turns. */
export function groundGeom(x: number, y: number, rot: number, def: ComponentDef): PartGeom {
  const p0 = def.pins[0];
  const pins = def.pins.map((p) => {
    const [ox, oy] = rotVec(p.x_mm - p0.x_mm, p.y_mm - p0.y_mm, rot);
    return { name: p.name, hole: '', x: x + ox, y: y + oy };
  });
  const body = localBody(def);
  const turns = ((rot % 4) + 4) % 4;
  const [bx, by] = rotVec(body.cx, body.cy, turns);
  const odd = turns % 2 === 1;
  return { pins, origin: [x, y], turns, centre: [x + bx, y + by], half: [(odd ? body.h : body.w) / 2, (odd ? body.w : body.h) / 2] };
}

/** Axis-aligned box in world mm. */
export interface MmRect {
  x0: number;
  y0: number;
  x1: number;
  y1: number;
}
/** Touching is fine. */
export const mmOverlap = (a: MmRect, b: MmRect) => a.x0 < b.x1 - 1e-9 && b.x0 < a.x1 - 1e-9 && a.y0 < b.y1 - 1e-9 && b.y0 < a.y1 - 1e-9;
/** The space a free-standing part takes: its body box plus every pin. Only the UI checks this (see docs/project-format.md). */
export function groundRect(g: PartGeom): MmRect {
  const r = { x0: g.centre[0] - g.half[0], y0: g.centre[1] - g.half[1], x1: g.centre[0] + g.half[0], y1: g.centre[1] + g.half[1] };
  for (const p of g.pins) {
    r.x0 = Math.min(r.x0, p.x);
    r.y0 = Math.min(r.y0, p.y);
    r.x1 = Math.max(r.x1, p.x);
    r.y1 = Math.max(r.y1, p.y);
  }
  return r;
}
/** Cell rect in mm. */
export const cellRectMm = (r: Rect): MmRect => ({ x0: r.x0 * PITCH, y0: r.y0 * PITCH, x1: r.x1 * PITCH, y1: r.y1 * PITCH });
/** Whether a free-standing part at pin 0 = (x, y) overlaps none of `blockers` (board, breadboards, other free parts). */
export const groundFits = (def: ComponentDef, x: number, y: number, rot: number, blockers: readonly MmRect[]) => {
  const r = groundRect(groundGeom(x, y, rot, def));
  return !blockers.some((b) => mmOverlap(r, b));
};
/** Pin 0 position (snapped) that puts the body centre of `def` at (cx, cy) for rotation `rot`. */
export function groundOriginForCentre(def: ComponentDef, cx: number, cy: number, rot: number): [number, number] {
  const b = localBody(def);
  const [ox, oy] = rotVec(b.cx, b.cy, rot);
  return [snapGround(cx - ox), snapGround(cy - oy)];
}
/**
 * Where a free-standing part goes when rotated one quarter turn: about its body centre first, then about pin 0.
 * Null when both collide ("no room to rotate").
 */
export function groundRotationTarget(def: ComponentDef, x: number, y: number, rot: number, blockers: readonly MmRect[]): { x: number; y: number; rot: number } | null {
  const next = (rot + 1) % 4;
  const c = groundGeom(x, y, rot, def).centre;
  const [ax, ay] = groundOriginForCentre(def, c[0], c[1], next);
  for (const [tx, ty] of [[ax, ay], [x, y]]) if (groundFits(def, tx, ty, next, blockers)) return { x: tx, y: ty, rot: next };
  return null;
}

export const partContains = (g: PartGeom, wx: number, wy: number) =>
  Math.abs(wx - g.centre[0]) <= g.half[0] && Math.abs(wy - g.centre[1]) <= g.half[1];

/** Pin of a part within `radius` mm, or null. For wires. */
export function partPinNear(g: PartGeom, wx: number, wy: number, radius: number): PartPin | null {
  let best: PartPin | null = null;
  let bd = radius * radius;
  for (const p of g.pins) {
    const d = (p.x - wx) ** 2 + (p.y - wy) ** 2;
    if (d <= bd) {
      bd = d;
      best = p;
    }
  }
  return best;
}

/** Resistor colour code: [band1, band2, multiplier] colour names, or null for 0 / out of range. */
export function resistorBands(ohms: number): [string, string, string] | null {
  if (!(ohms >= 1)) return null;
  const names = ['black', 'brown', 'red', 'orange', 'yellow', 'green', 'blue', 'violet', 'grey', 'white'];
  let exp = Math.floor(Math.log10(ohms)) - 1;
  let sig = Math.round(ohms / 10 ** exp);
  if (sig >= 100) {
    sig = Math.round(sig / 10);
    exp += 1;
  }
  if (exp < -2 || exp > 9) return null;
  const mult = exp === -1 ? 'gold' : exp === -2 ? 'silver' : names[exp];
  return [names[Math.floor(sig / 10)], names[sig % 10], mult];
}
