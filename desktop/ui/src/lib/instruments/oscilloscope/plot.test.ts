import { describe, expect, it } from 'vitest';
import { SCREEN_H, SCREEN_W, stepPath, voltsAt, xOf, yOf } from './plot';

describe('geometry', () => {
  it('maps volts and time onto the 340 x 220 screen and back', () => {
    expect(yOf(0, 1, 0)).toBe(SCREEN_H / 2);
    expect(yOf(1, 1, 0)).toBeCloseTo(SCREEN_H / 2 - 27.5);
    expect(yOf(0, 1, -3)).toBeCloseTo(SCREEN_H / 2 + 82.5); // 0 V three divisions below centre
    for (const v of [-2, 0, 3.3, 5]) expect(voltsAt(yOf(v, 0.5, 1.5), 0.5, 1.5)).toBeCloseTo(v, 9);
    expect(xOf(0.025, 0, 0.05)).toBe(SCREEN_W / 2);
  });
});

describe('stepPath', () => {
  // 50 Hz, 25 percent duty (5 ms high) over 100 ms; one screen of 100 ms.
  const t = [0, 0.005, 0.02, 0.025, 0.04, 0.045, 0.06, 0.065, 0.08, 0.085, 0.1];
  const v = [5, 0, 5, 0, 5, 0, 5, 0, 5, 0, 0];
  const s = { t, v };
  it('draws horizontal holds and vertical edges at the right columns', () => {
    const p = stepPath(s, 0, 0.1, 1, 0);
    const pts: [number, number][] = [];
    for (let i = 0; i < p.length; i += 2) pts.push([p[i], p[i + 1]]);
    const yHi = yOf(5, 1, 0);
    const yLo = yOf(0, 1, 0);
    // first segment: high from x=0 to the first edge at 5 ms = 17 px
    expect(pts[0]).toEqual([0, yHi]);
    expect(pts[1][0]).toBeCloseTo(17, 6);
    expect(pts[1][1]).toBe(yHi);
    expect(pts[2]).toEqual([pts[1][0], yLo]); // vertical edge
    // every x is non-decreasing and inside the screen
    expect(pts.every((q, i) => q[0] >= 0 && q[0] <= SCREEN_W && (i === 0 || q[0] >= pts[i - 1][0]))).toBe(true);
    // high time share of the path: 25 percent of the width
    let hi = 0;
    for (let i = 1; i < pts.length; i++) if (pts[i][1] === yHi && pts[i - 1][1] === yHi) hi += pts[i][0] - pts[i - 1][0];
    expect(hi / SCREEN_W).toBeCloseTo(0.25 * 0.9, 1); // five highs of 5 ms over 100 ms, last one shortened
  });
  it('starts with the value held at the left edge and ends at the data end', () => {
    const p = stepPath(s, 0.01, 0.05, 1, 0);
    expect(p[0]).toBe(0);
    expect(p[1]).toBe(yOf(0, 1, 0)); // low at 10 ms
    const q = stepPath({ t: [0, 1], v: [3, 3] }, 0, 4, 1, 0); // data ends a quarter in
    expect(q[q.length - 2]).toBeCloseTo(SCREEN_W / 4, 6);
  });
  it('breaks the line at open nets and draws nothing without data', () => {
    const p = stepPath({ t: [0, 1, 2, 3], v: [1, null, null, 2] }, 0, 3, 1, 0);
    expect(p.some(Number.isNaN)).toBe(true);
    expect(stepPath({ t: [], v: [] }, 0, 1, 1, 0)).toEqual([]);
    expect(stepPath({ t: [5], v: [1] }, 0, 1, 1, 0)).toEqual([]); // sample after the window
  });
});
