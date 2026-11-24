// Places a hover tip next to the cursor so it stays inside the canvas.
// Preferred spot: offset (dx, dy) right of and below the cursor. When that would
// overflow the right or bottom edge, the tip flips to the left of / above the cursor;
// the result is then clamped to the canvas with a margin.
export interface Box {
  w: number;
  h: number;
}

export function tipPlacement(
  mouse: readonly [number, number],
  offset: readonly [number, number],
  box: Box,
  tip: Box,
  margin = 8,
): { left: number; top: number } {
  const [mx, my] = mouse;
  const [dx, dy] = offset;
  let left = mx + dx;
  if (left + tip.w + margin > box.w) left = mx - dx - tip.w;
  let top = my + dy;
  if (top + tip.h + margin > box.h) top = my - dy - tip.h;
  left = Math.max(margin, Math.min(left, box.w - tip.w - margin));
  top = Math.max(margin, Math.min(top, box.h - tip.h - margin));
  return { left, top };
}

export type Pt2 = readonly [number, number];

/**
 * Places a floating picker beside an endpoint of a wire so it never covers the wire.
 * `pts` are the wire's points in screen px; `pts[0]` is the anchor endpoint. Sides are tried
 * perpendicular to the first segment first, then the other two. A side is taken when the box
 * stays inside the canvas and clears every segment by a few px. When none fits, the box goes
 * below/beside the anchor and tipPlacement clamps it inside the canvas.
 */
export function wirePickerPlacement(pts: readonly Pt2[], box: Box, size: Box, gap = 24, margin = 8): { left: number; top: number } {
  const [ax, ay] = pts[0];
  const [qx, qy] = pts[1] ?? pts[0];
  const { w, h } = size;
  const horizontal = Math.abs(qx - ax) >= Math.abs(qy - ay);
  const sides = {
    above: { left: ax - w / 2, top: ay - gap - h },
    below: { left: ax - w / 2, top: ay + gap },
    right: { left: ax + gap, top: ay - h / 2 },
    left: { left: ax - gap - w, top: ay - h / 2 },
  };
  const order = horizontal ? (['below', 'above', 'right', 'left'] as const) : (['right', 'left', 'below', 'above'] as const);
  const pad = 3;
  const hits = (r: { left: number; top: number }) => {
    const x0 = r.left - pad, x1 = r.left + w + pad, y0 = r.top - pad, y1 = r.top + h + pad;
    for (let i = 0; i + 1 < pts.length; i++) {
      const [p, q] = [pts[i], pts[i + 1]];
      const n = Math.max(1, Math.ceil(Math.hypot(q[0] - p[0], q[1] - p[1]) / 2));
      for (let s = 0; s <= n; s++) {
        const x = p[0] + ((q[0] - p[0]) * s) / n;
        const y = p[1] + ((q[1] - p[1]) * s) / n;
        if (x >= x0 && x <= x1 && y >= y0 && y <= y1) return true;
      }
    }
    return false;
  };
  const fits = (r: { left: number; top: number }) =>
    r.left >= margin && r.top >= margin && r.left + w <= box.w - margin && r.top + h <= box.h - margin;
  for (const side of order) {
    const r = sides[side];
    if (fits(r) && !hits(r)) return r;
  }
  return tipPlacement([ax, ay], [-w / 2, gap], box, size, margin);
}
