// Pure scope maths over the engine's step signals: a point (t, v) holds until the next point's
// time (zero-order hold; `v = null` = open net). Times are simulation seconds.

export interface Steps {
  t: number[];
  v: (number | null)[];
}
export type Edge = 'rising' | 'falling';

/** The signal restricted to `[a, b]`: a first point at `a` holding the value in effect there
 *  (if any sample precedes it), the samples inside, and a last point at `b`. */
export function clip(s: Steps, a: number, b: number): Steps {
  const t: number[] = [];
  const v: (number | null)[] = [];
  let held: number | null | undefined;
  for (let i = 0; i < s.t.length; i++) {
    if (s.t[i] <= a) held = s.v[i];
    else break;
  }
  if (held !== undefined) {
    t.push(a);
    v.push(held);
  }
  let last: number | null | undefined = held;
  for (let i = 0; i < s.t.length; i++) {
    if (s.t[i] > a && s.t[i] < b) {
      t.push(s.t[i]);
      v.push(s.v[i]);
    }
    if (s.t[i] < b) last = s.v[i];
  }
  if (last !== undefined && b > a) {
    t.push(b);
    v.push(last);
  }
  return { t, v };
}

export interface Stats {
  vmax: number;
  vmin: number;
  vpp: number;
}
/** Max / min / peak-to-peak of the signal inside `[a, b]`; null without a value there. */
export function stats(s: Steps, a: number, b: number): Stats | null {
  let hi = -Infinity;
  let lo = Infinity;
  for (const x of clip(s, a, b).v) {
    if (x === null) continue;
    if (x > hi) hi = x;
    if (x < lo) lo = x;
  }
  return hi < lo ? null : { vmax: hi, vmin: lo, vpp: hi - lo };
}

export interface Timing {
  freq: number | null;
  /** High time / period, 0..1. */
  duty: number | null;
  rises: number;
}
/** Below this peak-to-peak (volts) a signal counts as flat. */
export const MIN_VPP = 0.02;

/** Frequency and duty of the signal inside `[a, b]`, from its rising crossings of the mid level
 *  (between its own min and max). Needs two rising edges; duty is taken over whole periods
 *  (first to last rising edge). */
export function timing(s: Steps, a: number, b: number): Timing {
  const c = clip(s, a, b);
  const st = stats(c, a, b);
  const none: Timing = { freq: null, duty: null, rises: 0 };
  if (!st || st.vpp < MIN_VPP) return none;
  const mid = (st.vmax + st.vmin) / 2;
  const high = (x: number | null) => x !== null && x >= mid;
  const rises: number[] = [];
  for (let i = 0; i + 1 < c.t.length; i++) if (c.v[i] !== null && c.v[i + 1] !== null && !high(c.v[i]) && high(c.v[i + 1])) rises.push(c.t[i + 1]);
  if (rises.length < 2) return { ...none, rises: rises.length };
  const first = rises[0];
  const last = rises[rises.length - 1];
  let hi = 0;
  for (let i = 0; i + 1 < c.t.length; i++) {
    const from = Math.max(c.t[i], first);
    const to = Math.min(c.t[i + 1], last);
    if (to > from && high(c.v[i])) hi += to - from;
  }
  return { freq: (rises.length - 1) / (last - first), duty: hi / (last - first), rises: rises.length };
}

export interface TriggerOpts {
  /** Only crossings at or after / at or before these times. */
  from?: number;
  to?: number;
  /** Which crossing wins when several qualify. Default `last` (the newest). */
  pick?: 'first' | 'last';
}
/** Time of the signal crossing `level` in the given direction, or null. A crossing happens at
 *  the time of the point where the value passes the level (the signal holds until then). */
export function findTrigger(s: Steps, level: number, edge: Edge, o: TriggerOpts = {}): number | null {
  const from = o.from ?? -Infinity;
  const to = o.to ?? Infinity;
  let found: number | null = null;
  for (let i = 0; i + 1 < s.t.length; i++) {
    const p = s.v[i];
    const n = s.v[i + 1];
    if (p === null || n === null) continue;
    const hit = edge === 'rising' ? p < level && n >= level : p > level && n <= level;
    const at = s.t[i + 1];
    if (!hit || at < from || at > to) continue;
    found = at;
    if (o.pick === 'first') return at;
  }
  return found;
}
