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
