import { describe, expect, it } from 'vitest';
import { autoRoute, defaultColor, endNode, holeJson, isOrthogonal, orthogonalize, pickTarget, routeWire, toProject, type Pt, type Target } from './wires';

// Small deterministic PRNG so the property test is reproducible.
function rng(seed: number) {
  return () => ((seed = (seed * 1664525 + 1013904223) >>> 0) / 2 ** 32);
}

describe('orthogonal routing', () => {
  it('never produces a diagonal segment (property)', () => {
    const r = rng(7);
    const rp = (): Pt => [Math.round(r() * 200 - 100) / 4, Math.round(r() * 200 - 100) / 4];
    for (let i = 0; i < 2000; i++) {
      const a = rp();
      const b = rp();
      const via = Array.from({ length: Math.floor(r() * 4) }, rp);
      const mid = r() < 0.5 ? null : { axis: r() < 0.5 ? ('x' as const) : ('y' as const), v: r() * 50 - 25 };
      const path = routeWire(a, b, { via, mid });
      expect(isOrthogonal(path)).toBe(true);
      expect(path[0]).toEqual(a);
      expect(path[path.length - 1]).toEqual(b);
    }
  });
  it('aligned ends give one straight segment, others a Z with 90 degree bends', () => {
    expect(autoRoute([0, 0], [10, 0])).toEqual([[0, 0], [10, 0]]);
    expect(autoRoute([0, 0], [0, -7])).toEqual([[0, 0], [0, -7]]);
    expect(autoRoute([0, 0], [10, 4])).toEqual([[0, 0], [5, 0], [5, 4], [10, 4]]);
    expect(autoRoute([0, 0], [4, 10])).toEqual([[0, 0], [0, 5], [4, 5], [4, 10]]);
  });
  it('honours a dragged middle segment only on the matching axis', () => {
    expect(autoRoute([0, 0], [10, 4], { axis: 'x', v: 8 })).toEqual([[0, 0], [8, 0], [8, 4], [10, 4]]);
    expect(autoRoute([0, 0], [10, 4], { axis: 'y', v: 8 })).toEqual([[0, 0], [5, 0], [5, 4], [10, 4]]);
  });
  it('inserts corners for waypoints and drops redundant points', () => {
    expect(orthogonalize([[0, 0], [3, 4]])).toEqual([[0, 0], [3, 0], [3, 4]]);
    expect(orthogonalize([[0, 0], [2, 0], [5, 0]])).toEqual([[0, 0], [5, 0]]);
    expect(orthogonalize([[1, 1], [1, 1]])).toEqual([[1, 1]]);
  });
});

describe('endpoint snapping', () => {
  const t = (name: string, x: number, y: number, prio = 0): Target => ({ end: { kind: 'board', pin: name }, x, y, title: name, detail: '', prio });
  it('picks the nearest target inside the radius', () => {
    const c = [t('A', 0, 0), t('B', 2.54, 0), t('C', 5.08, 0)];
    expect(pickTarget(c, 2.2, 0.3, 2)?.end).toEqual({ kind: 'board', pin: 'B' });
    expect(pickTarget(c, 0.4, 0, 2)?.end).toEqual({ kind: 'board', pin: 'A' });
  });
  it('is generous but finite', () => {
    const c = [t('A', 0, 0)];
    expect(pickTarget(c, 2.4, 0, 2.5)).not.toBeNull();
    expect(pickTarget(c, 3.1, 0, 2.5)).toBeNull();
  });
  it('prefers the higher priority on a tie', () => {
    const c = [t('hole', 1, 1, 1), t('pin', 1, 1, 2), t('board', 1, 1, 0)];
    expect(pickTarget(c, 1, 1, 2)?.title).toBe('pin');
  });
});

describe('colours and core JSON', () => {
  const board = (pin: string) => ({ kind: 'board' as const, pin });
  const hole = (h: string) => ({ kind: 'hole' as const, bb: 0, hole: h });
  it('defaults by net hint', () => {
    expect(defaultColor(board('5V'), hole('a1'), 0)).toBe('red');
    expect(defaultColor(board('GND'), hole('a1'), 0)).toBe('black');
    expect(defaultColor(hole('a1'), hole('T-3'), 0)).toBe('black');
    expect(defaultColor(hole('T+0'), hole('a1'), 0)).toBe('red');
    expect(defaultColor(board('D13'), hole('a1'), 0)).not.toMatch(/red|black/);
  });
  it('maps ends to core Node JSON', () => {
    expect(endNode(board('D13'))).toEqual({ BoardPin: 'D13' });
    expect(endNode(hole('a5'))).toEqual({ Hole: { breadboard: 0, hole: { Strip: { col: 'a', row: 5 } } } });
    expect(holeJson('B-49')).toEqual({ Rail: { side: 'Bottom', polarity: 'Minus', index: 49 } });
    expect(endNode({ kind: 'part', part: 'led1', pin: 'anode' })).toEqual({ Pin: { component: 'led1', pin: 'anode' } });
  });
  it('builds engine project JSON with wires and colours', () => {
    const p = toProject({
      board: 'uno',
      bbs: [{ id: 0, preset: 'full', x: 30, y: 0, rot: 0 }],
      parts: [{ id: 'led1', component: 'led', bb: 0, hole: 'b3', rot: 1, props: { color: 'red' } }],
      wires: [{ id: 'w1', a: board('D13'), b: hole('a3'), color: 'blue', via: [], mid: null }],
    });
    expect(p.breadboards[0]).toEqual({ id: 0, preset: 'Full', origin_cell: { x: 30, y: 0 }, rotation: 0 });
    expect(p.components[0].rotation).toBe('R90');
    expect(p.wires).toEqual([{ a: { BoardPin: 'D13' }, b: { Hole: { breadboard: 0, hole: { Strip: { col: 'a', row: 3 } } } } }]);
    expect(p.wire_colors[0].color).toBe(4);
  });
});
