// Wires: orthogonal routing, endpoint snapping, net-hint colours and the core/engine JSON mapping.
// Pure functions (no DOM, no store) so they are unit-tested in wires.test.ts.
import type { BB, CoreNode, Part, Wire, WireColorName, WireEnd } from './types';

export type Pt = [number, number];

// ---------------------------------------------------------------- routing

const EPS = 1e-6;
const same = (a: Pt, b: Pt) => Math.abs(a[0] - b[0]) < EPS && Math.abs(a[1] - b[1]) < EPS;

/** Make a polyline axis-aligned by inserting a horizontal-then-vertical corner where two points are not aligned,
 * then drop repeated points and collinear middles. Every segment of the result is horizontal or vertical. */
export function orthogonalize(pts: Pt[]): Pt[] {
  const out: Pt[] = [];
  const push = (p: Pt) => {
    if (!out.length || !same(out[out.length - 1], p)) out.push(p);
  };
  pts.forEach((p, i) => {
    if (i > 0) {
      const q = pts[i - 1];
      if (Math.abs(q[0] - p[0]) > EPS && Math.abs(q[1] - p[1]) > EPS) push([p[0], q[1]]);
    }
    push(p);
  });
  // Collinear middles (including U-turn spurs) add nothing.
  for (let i = out.length - 2; i > 0; i--) {
    const [a, b, c] = [out[i - 1], out[i], out[i + 1]];
    if ((Math.abs(a[0] - b[0]) < EPS && Math.abs(b[0] - c[0]) < EPS) || (Math.abs(a[1] - b[1]) < EPS && Math.abs(b[1] - c[1]) < EPS)) out.splice(i, 1);
  }
  return out;
}

/** Automatic route: straight when aligned, else a Z with the middle segment at `mid` (default halfway). */
export function autoRoute(a: Pt, b: Pt, mid: Wire['mid'] = null): Pt[] {
  const dx = b[0] - a[0];
  const dy = b[1] - a[1];
  if (Math.abs(dx) < EPS || Math.abs(dy) < EPS) return [a, b];
  const axis: 'x' | 'y' = Math.abs(dx) >= Math.abs(dy) ? 'x' : 'y';
  const m = mid && mid.axis === axis ? mid.v : axis === 'x' ? a[0] + dx / 2 : a[1] + dy / 2;
  return orthogonalize(axis === 'x' ? [a, [m, a[1]], [m, b[1]], b] : [a, [a[0], m], [b[0], m], b]);
}

/** Full route of a wire between its resolved end points. */
export function routeWire(a: Pt, b: Pt, w: Pick<Wire, 'via' | 'mid'>): Pt[] {
  return w.via.length ? orthogonalize([a, ...w.via, b]) : autoRoute(a, b, w.mid);
}

export const isOrthogonal = (path: Pt[]) =>
  path.every((p, i) => i === 0 || Math.abs(p[0] - path[i - 1][0]) < EPS || Math.abs(p[1] - path[i - 1][1]) < EPS);

/** Distance from `p` to segment `a`-`b`. */
export function distToSegment(p: Pt, a: Pt, b: Pt): number {
  const dx = b[0] - a[0];
  const dy = b[1] - a[1];
  const l2 = dx * dx + dy * dy;
  const t = l2 ? Math.max(0, Math.min(1, ((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l2)) : 0;
  return Math.hypot(p[0] - (a[0] + t * dx), p[1] - (a[1] + t * dy));
}
/** Nearest segment of a path: its index (segment i runs path[i] to path[i+1]) and distance. */
export function nearestSegment(path: Pt[], p: Pt): { index: number; dist: number } {
  let best = { index: -1, dist: Infinity };
  for (let i = 0; i + 1 < path.length; i++) {
    const d = distToSegment(p, path[i], path[i + 1]);
    if (d < best.dist) best = { index: i, dist: d };
  }
  return best;
}
/** Unit vector pointing from the end into the wire (along its first/last segment). */
export function endDir(path: Pt[], which: 'a' | 'b'): Pt {
  const [p, q] = which === 'a' ? [path[0], path[1]] : [path[path.length - 1], path[path.length - 2]];
  if (!q) return [0, -1];
  const l = Math.hypot(q[0] - p[0], q[1] - p[1]) || 1;
  return [(q[0] - p[0]) / l, (q[1] - p[1]) / l];
}
export const snapGrid = (v: number, step = 0.635) => Math.round(v / step) * step;

/** Whether segment `i` of `path` may be dragged. Every segment can: dragging an end segment inserts a stub bend
 * so the pin end stays attached. */
export const isMovableSegment = (path: Pt[], i: number) => i >= 0 && i + 1 < path.length;
/** Axis a segment moves along when dragged: a horizontal segment moves vertically ('y'), a vertical one horizontally ('x'). */
export const segmentMoveAxis = (path: Pt[], i: number): 'x' | 'y' => (Math.abs(path[i][1] - path[i + 1][1]) < EPS ? 'y' : 'x');

/** Move segment `i` to coordinate `v` on its perpendicular axis. The path stays orthogonal, both ends stay put and
 * degenerate (zero-length / collinear) pieces are dropped. Moving an end segment (or a straight wire) adds a stub
 * from the pin. Returns the new full path, or null if there is no such segment. */
export function moveSegment(path: Pt[], i: number, v: number): Pt[] | null {
  if (!isMovableSegment(path, i)) return null;
  const ax = segmentMoveAxis(path, i) === 'x' ? 0 : 1;
  const at = (p: Pt): Pt => (ax === 0 ? [v, p[1]] : [p[0], v]);
  const n = path.length;
  const next: Pt[] = [];
  path.forEach((p, j) => {
    if (j === n - 1 && i + 1 === j) next.push(at(p)); // stub: shifted copy before the fixed last pin
    next.push(j === i || j === i + 1 ? at(p) : [p[0], p[1]]);
    if (j === 0 && i === 0) next.splice(0, 1, [p[0], p[1]], at(p)); // stub: fixed first pin, then shifted copy
  });
  // The fixed end pins themselves (j===0 / j===n-1) must not move.
  next[0] = [path[0][0], path[0][1]];
  next[next.length - 1] = [path[n - 1][0], path[n - 1][1]];
  return orthogonalize(next);
}

/** Header pitch: 0.1 inch. */
export const GRID = 2.54;

/** Sorted, de-duplicated hole-row/column coordinates (rounded to 0.01 mm) from a list of points on one axis. */
export function gridLines(values: number[]): number[] {
  return [...new Set(values.map((v) => Math.round(v * 100) / 100))].sort((a, b) => a - b);
}

/** Snap `v` to the 0.1 inch grid whose phase is that of the nearest line in `lines` (hole rows/columns, board pins),
 * so wire segments line up with pin rows and columns. With no lines it is the plain 2.54 mm grid. Binary search. */
export function snapAxis(v: number, lines: number[], step = GRID): number {
  if (!lines.length) return Math.round(v / step) * step;
  let lo = 0;
  let hi = lines.length - 1;
  while (hi - lo > 1) {
    const m = (lo + hi) >> 1;
    if (lines[m] <= v) lo = m;
    else hi = m;
  }
  const l = Math.abs(lines[lo] - v) <= Math.abs(lines[hi] - v) ? lines[lo] : lines[hi];
  return l + Math.round((v - l) / step) * step;
}

/** Snap a point; `free` (Alt/Option held) returns it unchanged. */
export function snapPoint(p: Pt, xs: number[], ys: number[], free = false): Pt {
  return free ? [p[0], p[1]] : [snapAxis(p[0], xs), snapAxis(p[1], ys)];
}

// ---------------------------------------------------------------- snapping

export interface Target {
  end: WireEnd;
  x: number;
  y: number;
  title: string;
  detail: string;
  /** Ties on distance go to the higher priority (part pin over hole over board pin). */
  prio: number;
}
/** Nearest target within `radius` mm; equal distance prefers the higher priority. */
export function pickTarget(cands: Target[], wx: number, wy: number, radius: number): Target | null {
  let best: Target | null = null;
  let bd = Infinity;
  for (const c of cands) {
    const d = Math.hypot(c.x - wx, c.y - wy);
    if (d > radius) continue;
    if (!best || d < bd - 1e-9 || (Math.abs(d - bd) <= 1e-9 && c.prio > best.prio)) {
      bd = d;
      best = c;
    }
  }
  return best;
}
export const sameEnd = (a: WireEnd, b: WireEnd) => JSON.stringify(a) === JSON.stringify(b);

// ---------------------------------------------------------------- colours

export const WIRE_COLORS: { name: WireColorName; hex: string; label: string }[] = [
  { name: 'red', hex: '#e03d3d', label: 'Red' },
  { name: 'orange', hex: '#f08a24', label: 'Orange' },
  { name: 'yellow', hex: '#f2c230', label: 'Yellow' },
  { name: 'green', hex: '#2fa84f', label: 'Green' },
  { name: 'blue', hex: '#2f7de1', label: 'Blue' },
  { name: 'purple', hex: '#8b5cf6', label: 'Purple' },
  { name: 'white', hex: '#eceff4', label: 'White' },
  { name: 'black', hex: '#3a3f47', label: 'Black' },
];
export const colorHex = (c: WireColorName) => WIRE_COLORS.find((x) => x.name === c)?.hex ?? '#888';
/** Engine `WIRE_COLORS` order (engine/src/project.rs): Red Orange Yellow Green Blue Purple White Black. */
export const engineColorIndex = (c: WireColorName) => Math.max(0, WIRE_COLORS.findIndex((x) => x.name === c));

const PALETTE: WireColorName[] = ['blue', 'green', 'yellow', 'orange', 'purple', 'white'];
function hint(e: WireEnd): WireColorName | null {
  if (e.kind === 'board') {
    if (/^(5V|3V3|VIN|IOREF)$/.test(e.pin)) return 'red';
    if (e.pin.startsWith('GND')) return 'black';
  } else if (e.kind === 'hole') {
    if (/^[TB]\+/.test(e.hole)) return 'red';
    if (/^[TB]-/.test(e.hole)) return 'black';
  }
  return null;
}
/** Default colour: red for supply, black for ground, else cycling the palette by wire number. */
export function defaultColor(a: WireEnd, b: WireEnd, n: number): WireColorName {
  return hint(a) ?? hint(b) ?? PALETTE[n % PALETTE.length];
}

// ---------------------------------------------------------------- core / engine JSON

/** Hole id (`a5`, `T+0`) as core `Hole` JSON. */
export function holeJson(id: string): unknown {
  const c = id[0];
  if (c === 'T' || c === 'B') return { Rail: { side: c === 'T' ? 'Top' : 'Bottom', polarity: id[1] === '+' ? 'Plus' : 'Minus', index: Number(id.slice(2)) } };
  return { Strip: { col: c, row: Number(id.slice(1)) } };
}
export function endNode(e: WireEnd): CoreNode {
  if (e.kind === 'board') return { BoardPin: e.pin };
  if (e.kind === 'hole') return { Hole: { breadboard: e.bb, hole: holeJson(e.hole) } };
  return { Pin: { component: e.part, pin: e.pin } };
}

const PRESET_NAME: Record<string, string> = { full: 'Full', half: 'Half', full_split: 'FullSplit', mini: 'Mini' };
const ROT = ['R0', 'R90', 'R180', 'R270'];
export interface ProjectInput {
  board: string;
  bbs: BB[];
  parts: Part[];
  wires: Wire[];
}
/** Engine `Project` JSON (what `sim_apply_schematic` and `schematic_save` take). */
export function toProject(s: ProjectInput) {
  return {
    board: s.board,
    breadboards: s.bbs.map((b) => ({ id: b.id, preset: PRESET_NAME[b.preset] ?? 'Full', origin_cell: { x: b.x, y: b.y }, rotation: b.rot })),
    board_origin: { x: 0, y: 0 },
    components: s.parts.map((p) => ({
      id: p.id,
      component: p.component,
      // A free-standing part has `ground` instead of `origin` (docs/project-format.md).
      ...(p.ground ? { ground: { x_mm: p.ground.x, y_mm: p.ground.y } } : { origin: [p.bb, holeJson(p.hole)] }),
      rotation: ROT[p.rot % 4],
      resistance_ohm: p.props.resistance_ohm ?? null,
      color: p.props.color ?? null,
    })),
    wires: s.wires.map((w) => ({ a: endNode(w.a), b: endNode(w.b) })),
    wire_colors: s.wires.map((w) => ({ a: endNode(w.a), b: endNode(w.b), color: engineColorIndex(w.color) })),
    hex_path: '',
    // Editor-only state the engine round-trips untouched: ids, UI-form ends (with board pin slot), routing, colour.
    ui: { wires: s.wires.map((w) => ({ id: w.id, a: w.a, b: w.b, via: w.via, mid: w.mid, color: w.color })) },
  };
}
