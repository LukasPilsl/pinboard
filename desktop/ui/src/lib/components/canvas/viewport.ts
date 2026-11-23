// Pan/zoom math. A view maps world mm to screen px: sx = x + wx * k, sy = y + wy * k.
export interface View {
  x: number;
  y: number;
  k: number;
}
export const MIN_K = 0.5;
export const MAX_K = 400;

export const toScreen = (v: View, wx: number, wy: number): [number, number] => [v.x + wx * v.k, v.y + wy * v.k];
export const toWorld = (v: View, sx: number, sy: number): [number, number] => [(sx - v.x) / v.k, (sy - v.y) / v.k];

const clampK = (k: number) => Math.min(MAX_K, Math.max(MIN_K, k));

/** Zoom by `factor` keeping the world point under screen (sx, sy) fixed. */
export function zoomAt(v: View, sx: number, sy: number, factor: number): View {
  const k = clampK(v.k * factor);
  const f = k / v.k;
  return { k, x: sx - (sx - v.x) * f, y: sy - (sy - v.y) * f };
}

export const panBy = (v: View, dx: number, dy: number): View => ({ ...v, x: v.x + dx, y: v.y + dy });

/** View that centres the world rect (x0,y0,x1,y1) in a w x h screen with `margin` px around it. */
export function fitRect(rect: [number, number, number, number], w: number, h: number, margin = 48): View {
  const [x0, y0, x1, y1] = rect;
  const k = clampK(Math.min((w - 2 * margin) / (x1 - x0), (h - 2 * margin) / (y1 - y0)));
  return { k, x: (w - (x1 - x0) * k) / 2 - x0 * k, y: (h - (y1 - y0) * k) / 2 - y0 * k };
}

/** SVG viewBox string (world mm) for a screen of w x h px. */
export const viewBox = (v: View, w: number, h: number): string => `${-v.x / v.k} ${-v.y / v.k} ${w / v.k} ${h / v.k}`;

/** Grid pitch in mm: 2.54 mm scaled by powers of two so dots stay 14 to 56 px apart. */
export function gridPitch(k: number, minPx = 14): number {
  let p = 2.54;
  while (p * k < minPx) p *= 2;
  while (p * k > minPx * 4) p /= 2;
  return p;
}
