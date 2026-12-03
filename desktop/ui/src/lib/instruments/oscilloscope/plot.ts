// Screen geometry and the step-path builder (the "decimation consumer": the engine already
// min/max-decimated to at most two points per pixel pair; this maps them onto the screen).
import type { Steps } from './measure';
import { H_DIVS, V_DIVS } from './ranges';

export const SCREEN_W = 340;
export const SCREEN_H = 220;
const divW = SCREEN_W / H_DIVS;
const divH = SCREEN_H / V_DIVS;

/** Screen x of time `t` for a window starting at `left` and `span` seconds wide. */
export const xOf = (t: number, left: number, span: number) => ((t - left) / span) * SCREEN_W;
/** Screen y of volts `v`: `pos` divisions above the centre line is 0 V. */
export const yOf = (v: number, vdiv: number, pos: number) => SCREEN_H / 2 - (v / vdiv + pos) * divH;
/** Inverse of `yOf`. */
export const voltsAt = (y: number, vdiv: number, pos: number) => ((SCREEN_H / 2 - y) / divH - pos) * vdiv;
export const gridX = (i: number) => i * divW;
export const gridY = (i: number) => i * divH;

/** The signal as a screen polyline `[x0, y0, x1, y1, ...]` with hold semantics (horizontal to the
 *  next point's time, then vertical). Segments with an open net are broken by `NaN` pairs. Only the
 *  part inside the window is returned, extended to the screen edges. */
export function stepPath(s: Steps, left: number, span: number, vdiv: number, pos: number): number[] {
  const out: number[] = [];
  const right = left + span;
  let held: number | null | undefined;
  let i = 0;
  while (i < s.t.length && s.t[i] <= left) held = s.v[i++];
  const pts: [number, number | null][] = [];
  if (held !== undefined) pts.push([left, held]);
  for (; i < s.t.length && s.t[i] < right; i++) pts.push([s.t[i], s.v[i]]);
  if (!pts.length) return out;
  // The last point holds to the next point (outside the window) or to the end of the data.
  const end = i < s.t.length ? right : Math.min(right, s.t[s.t.length - 1]);
  let broken = false;
  let px = 0;
  let py = 0;
  const put = (x: number, y: number) => {
    out.push(x, y);
    px = x;
    py = y;
  };
  for (let k = 0; k < pts.length; k++) {
    const [t, v] = pts[k];
    const x = Math.min(SCREEN_W, Math.max(0, xOf(t, left, span)));
    if (v === null) {
      if (!broken && out.length) out.push(NaN, NaN);
      broken = true;
      continue;
    }
    const y = yOf(v, vdiv, pos);
    if (broken || !out.length) put(x, y);
    else {
      put(x, py);
      put(x, y);
    }
    broken = false;
  }
  const last = pts[pts.length - 1];
  if (last[1] !== null) {
    const x = Math.min(SCREEN_W, Math.max(0, xOf(end, left, span)));
    if (x > px) put(x, py);
  }
  return out;
}
