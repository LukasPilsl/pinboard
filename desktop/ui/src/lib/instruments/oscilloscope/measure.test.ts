import { describe, expect, it } from 'vitest';
import { clip, findTrigger, stats, timing, type Steps } from './measure';

/** Square wave of `freq` Hz and `duty` as engine-style step points over [0, end]. */
function square(freq: number, duty: number, end: number, hi = 5, lo = 0): Steps {
  const t = [0];
  const v: (number | null)[] = [hi];
  const P = 1 / freq;
  for (let k = 0; k * P < end; k++) {
    for (const [at, val] of [
      [k * P + duty * P, lo],
      [(k + 1) * P, hi],
    ] as const)
      if (at < end && at > 0) {
        t.push(at);
        v.push(val);
      }
  }
  t.push(end);
  v.push(v[v.length - 1]);
  return { t, v };
}

describe('findTrigger', () => {
  const s: Steps = { t: [0, 1, 2, 3, 4, 5], v: [0, 5, 5, 0, 0, 5] };
  it('finds rising and falling crossings at the time the value passes the level', () => {
    expect(findTrigger(s, 2.5, 'rising')).toBe(5); // newest by default
    expect(findTrigger(s, 2.5, 'rising', { pick: 'first' })).toBe(1);
    expect(findTrigger(s, 2.5, 'falling')).toBe(3);
  });
  it('honours from / to', () => {
    expect(findTrigger(s, 2.5, 'rising', { from: 2 })).toBe(5);
    expect(findTrigger(s, 2.5, 'rising', { to: 4 })).toBe(1);
    expect(findTrigger(s, 2.5, 'rising', { from: 2, to: 4 })).toBeNull();
  });
  it('level on a value counts as reached, not as a crossing of a flat line', () => {
    expect(findTrigger({ t: [0, 1], v: [0, 2.5] }, 2.5, 'rising')).toBe(1);
    expect(findTrigger({ t: [0, 1, 2], v: [2.5, 2.5, 2.5] }, 2.5, 'rising')).toBeNull();
    expect(findTrigger({ t: [0, 1], v: [5, 2.5] }, 2.5, 'falling')).toBe(1);
  });
  it('ignores open nets and empty input', () => {
    expect(findTrigger({ t: [0, 1, 2], v: [0, null, 5] }, 2.5, 'rising')).toBeNull();
    expect(findTrigger({ t: [], v: [] }, 1, 'rising')).toBeNull();
    expect(findTrigger({ t: [0], v: [1] }, 0.5, 'falling')).toBeNull();
  });
});

describe('clip / stats', () => {
  const s = square(1, 0.5, 4);
  it('anchors at the left edge with the held value and ends at the right edge', () => {
    const c = clip(s, 0.75, 2.25);
    expect(c.t[0]).toBe(0.75);
    expect(c.v[0]).toBe(0); // low phase of period 0
    expect(c.t[c.t.length - 1]).toBe(2.25);
    expect(c.t.every((x, i) => i === 0 || x > c.t[i - 1])).toBe(true);
  });
  it('vmax / vmin / vpp over the window only', () => {
    expect(stats(s, 0.1, 0.4)).toEqual({ vmax: 5, vmin: 5, vpp: 0 });
    expect(stats(s, 0, 1)).toEqual({ vmax: 5, vmin: 0, vpp: 5 });
    expect(stats({ t: [0, 1], v: [null, null] }, 0, 1)).toBeNull();
    expect(stats({ t: [], v: [] }, 0, 1)).toBeNull();
  });
});

describe('timing', () => {
  it('measures frequency and duty of 490 Hz at 25 percent', () => {
    const m = timing(square(490, 0.25, 0.1), 0, 0.1);
    expect(m.freq!).toBeCloseTo(490, 0);
    expect(m.duty!).toBeCloseTo(0.25, 2);
    expect(m.rises).toBeGreaterThan(40);
  });
  it('1 kHz 50 percent and an offset square wave', () => {
    const m = timing(square(1000, 0.5, 0.02, 3.3, 0.5), 0, 0.02);
    expect(m.freq!).toBeCloseTo(1000, 0);
    expect(m.duty!).toBeCloseTo(0.5, 2);
  });
  it('needs two rising edges, and a flat or noisy-flat signal has none', () => {
    expect(timing(square(1, 0.5, 1.5), 0, 1.5)).toMatchObject({ freq: null, duty: null, rises: 1 });
    expect(timing({ t: [0, 1], v: [3, 3] }, 0, 1)).toEqual({ freq: null, duty: null, rises: 0 });
    expect(timing({ t: [0, 1, 2, 3], v: [1, 1.005, 1, 1.005] }, 0, 3).freq).toBeNull(); // under 20 mV
  });
  it('is measured over the window, not the whole buffer', () => {
    const s = square(100, 0.5, 1);
    expect(timing(s, 0, 0.5).freq!).toBeCloseTo(100, 0);
    expect(timing(s, 0.5, 0.505).freq).toBeNull(); // under one period in view
  });
});
