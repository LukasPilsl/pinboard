/** Exponential approach of `cur` to `target` over `dtMs` (time constant `tauMs`); snaps when close. */
export function ease(cur: number, target: number, dtMs: number, tauMs = 70): number {
  const v = cur + (target - cur) * (1 - Math.exp(-dtMs / tauMs));
  return Math.abs(target - v) < 0.01 ? target : v;
}
