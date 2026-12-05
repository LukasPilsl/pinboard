// Free-standing parts: ground snapping, occupancy, drag/attach/detach, rotation, undo, project JSON.
import { describe, expect, it } from 'vitest';
import { PITCH, groundGeom, groundRect, groundRotationTarget, mmOverlap, mountOf, snapGround, type Layouts } from './geometry';
import { mockComponents, mockLayout, mockPresets } from './mock';
import { CircuitStore } from './store.svelte';
import { toProject } from './wires';
import { fromProject } from '../project/fromProject';

const layouts: Layouts = Object.fromEntries(mockPresets().map((p) => [p.id, mockLayout(p.id)]));
const defs = Object.fromEntries(mockComponents().map((d) => [d.name, d]));
const onGrid = (v: number) => Math.abs(v / PITCH - Math.round(v / PITCH)) < 1e-9;

function store() {
  const s = new CircuitStore();
  s.layouts = layouts;
  s.defs = defs;
  s.boardRect = { x0: 0, y0: 0, x1: 27, y1: 21 }; // Uno-sized box in cells
  s.bbs = [{ id: 0, preset: 'full', x: 30, y: 0, rot: 0 }];
  return s;
}

describe('mount modes', () => {
  it('ship as designed', () => {
    const free = ['battery-9v', 'battery-2xaa', 'battery-4xaa', 'battery-coin-cr2032', 'power-supply'];
    const any = ['servo', 'dc-motor', 'hc-sr04', 'keypad-4x4', 'joystick', 'rotary-encoder', 'buzzer-active'];
    for (const d of Object.values(defs)) {
      const want = free.includes(d.name) ? 'free' : any.includes(d.name) ? 'any' : 'breadboard';
      expect(mountOf(d), d.name).toBe(want);
    }
  });
  it('every free or any part has all pins on the 2.54 mm grid relative to pin 0', () => {
    for (const d of Object.values(defs).filter((x) => mountOf(x) !== 'breadboard')) {
      for (const rot of [0, 1, 2, 3]) {
        const g = groundGeom(snapGround(41.3), snapGround(-17.7), rot, d);
        for (const p of g.pins) {
          expect(onGrid(p.x), `${d.name} rot ${rot} pin ${p.name} x`).toBe(true);
          expect(onGrid(p.y), `${d.name} rot ${rot} pin ${p.name} y`).toBe(true);
        }
      }
    }
  });
});

describe('ground placement', () => {
  it('snaps pin 0 to the grid and refuses overlaps with the board, a breadboard and another free part', () => {
    const s = store();
    expect(snapGround(3.5)).toBeCloseTo(PITCH, 12);
    expect(Object.is(snapGround(-0.2), 0)).toBe(true);
    const a = s.addGroundPart('battery-9v', 100.3, 90.9, 0);
    expect(a?.ground).toBeTruthy();
    expect(onGrid(a!.ground!.x) && onGrid(a!.ground!.y)).toBe(true);
    // On the board art, on the breadboard, on the first battery: refused with the app's toast.
    for (const [x, y] of [[10, 10], [30 * PITCH + 20, 20], [a!.ground!.x + 5, a!.ground!.y]]) {
      const before = s.parts.length;
      expect(s.addGroundPart('battery-9v', x, y, 0)).toBeNull();
      expect(s.parts.length).toBe(before);
      expect(s.toasts.at(-1)?.text).toBe('No room here.');
    }
    // Touching is fine: right next to the first battery.
    const r = groundRect(s.geom(a!)!);
    const b = s.addGroundPart('battery-9v', r.x1 + 7.62 + PITCH, a!.ground!.y, 0);
    expect(b).not.toBeNull();
    // A breadboard cannot be dropped on a free part either.
    expect(s.addBB('mini', Math.round(a!.ground!.x / PITCH), Math.round(a!.ground!.y / PITCH), 0)).toBeNull();
  });

  it('moves, rotates through all four turns, deletes and undoes', () => {
    const s = store();
    const p = s.addGroundPart('power-supply', 200, 120, 0)!;
    for (let i = 1; i <= 4; i++) {
      expect(s.rotatePart(p.id), `turn ${i}`).toBe(true);
      expect(s.partById(p.id)!.rot).toBe(i % 4);
      expect(onGrid(s.partById(p.id)!.ground!.x)).toBe(true);
    }
    const start = { ...s.partById(p.id)!.ground! };
    expect(s.dragPart(p.id, start.x + 5 * PITCH + 0.4, start.y - 2 * PITCH, { done: false })).toBe(true);
    expect(s.partById(p.id)!.ground).toEqual({ x: snapGround(start.x + 5 * PITCH), y: snapGround(start.y - 2 * PITCH) });
    // Cannot be dragged onto the board.
    expect(s.dragPart(p.id, 10, 10)).toBe(false);
    expect(s.partById(p.id)!.ground!.x).toBeCloseTo(start.x + 5 * PITCH, 9);
    // Undo walks back through drag, four rotations and the placement; redo returns.
    s.undo();
    expect(s.partById(p.id)!.ground).toEqual(start);
    for (let i = 0; i < 5; i++) s.undo();
    expect(s.parts).toHaveLength(0);
    s.redo();
    expect(s.parts).toHaveLength(1);
    s.selection = { kind: 'part', id: p.id };
    s.deleteSelected();
    expect(s.parts).toHaveLength(0);
  });

  it('refuses to rotate when the turn would collide (walls above and below)', () => {
    const def = defs['battery-9v'];
    const r = groundRect(groundGeom(200.66, 101.6, 0, def));
    const walls = [
      { x0: -1e4, y0: -1e4, x1: 1e4, y1: r.y0 },
      { x0: -1e4, y0: r.y1, x1: 1e4, y1: 1e4 },
    ];
    expect(groundRotationTarget(def, 200.66, 101.6, 0, walls)).toBeNull();
    // Without walls every one of the four turns works and lands on the grid.
    let rot = 0;
    let pos: [number, number] = [snapGround(200), snapGround(101)];
    for (let i = 0; i < 4; i++) {
      const t = groundRotationTarget(def, pos[0], pos[1], rot, []);
      expect(t).not.toBeNull();
      expect(t!.rot).toBe((rot + 1) % 4);
      expect(onGrid(t!.x) && onGrid(t!.y)).toBe(true);
      rot = t!.rot;
      pos = [t!.x, t!.y];
    }
    expect(rot).toBe(0);
  });

  it('wires follow a free part pin through a drag', () => {
    const s = store();
    const p = s.addGroundPart('battery-9v', 200, 120, 0)!;
    s.wires = [{ id: 'w1', a: { kind: 'part', part: p.id, pin: 'plus' }, b: { kind: 'hole', bb: 0, hole: 'a1' }, color: 'red', colorSet: true, via: [], mid: null }];
    const before = s.endMm(s.wires[0].a)!;
    s.dragPart(p.id, p.ground!.x + 4 * PITCH, p.ground!.y);
    const after = s.endMm(s.wires[0].a)!;
    expect(after[0] - before[0]).toBeCloseTo(4 * PITCH, 9);
    expect(after[1]).toBeCloseTo(before[1], 9);
  });
});

describe('any parts attach and detach', () => {
  it('breadboard-only parts never stand on the ground', () => {
    const s = store();
    s.parts = [{ id: 'r1', component: 'resistor', bb: 0, hole: 'c10', rot: 0, props: {} }];
    expect(s.dragPart('r1', 60, 120)).toBe(false);
    expect(s.partById('r1')!.ground).toBeUndefined();
  });
  it('a free-only battery never plugs into holes, even dragged over them', () => {
    const s = store();
    const p = s.addGroundPart('battery-9v', 200, 120, 0)!;
    const h = s.holeMm(0, 'c10')!;
    expect(s.dragPart(p.id, h[0], h[1])).toBe(false);
    expect(s.partById(p.id)!.ground).toBeTruthy();
  });
  it('a servo plugs into holes when dragged over them and detaches when dragged off', () => {
    const s = store();
    const p = s.addGroundPart('servo', 200, 120, 1)!;
    const h = s.holeMm(0, 'c10')!;
    expect(s.dragPart(p.id, h[0], h[1], { done: false })).toBe(true);
    const on = s.partById(p.id)!;
    expect(on.ground).toBeUndefined();
    expect([on.bb, on.hole]).toEqual([0, 'c10']);
    const g = s.geom(on)!;
    expect(g.pins[0].hole).toBe('c10');
    expect(g.pins.every((x) => x.hole !== '')).toBe(true);
    // Off the breadboard to the ground again.
    expect(s.dragPart(p.id, 200, 160)).toBe(true);
    expect(s.partById(p.id)!.ground).toEqual({ x: snapGround(200), y: snapGround(160) });
    expect(s.partById(p.id)!.bb).toBe(-1);
  });
});

describe('project JSON', () => {
  it('writes ground instead of origin and reads it back', () => {
    const s = store();
    s.addGroundPart('battery-9v', 200, 120, 3);
    s.parts = [...s.parts, { id: 'r1', component: 'resistor', bb: 0, hole: 'c10', rot: 0, props: { resistance_ohm: 330 } }];
    const j: any = JSON.parse(JSON.stringify(toProject({ board: 'uno', bbs: s.bbs, parts: s.parts, wires: [] })));
    expect(j.components[0].origin).toBeUndefined();
    expect(j.components[0].ground.x_mm).toBeCloseTo(snapGround(200), 9);
    expect(j.components[0].rotation).toBe('R270');
    expect(j.components[1].origin).toEqual([0, { Strip: { col: 'c', row: 10 } }]);
    expect(j.components[1].ground).toBeUndefined();
    const l = fromProject(j);
    expect(l.parts).toEqual(s.parts);
  });
  it('rejects malformed ground positions with a clear error', () => {
    const base: any = { components: [{ id: 'b', component: 'battery-9v', rotation: 'R0' }] };
    for (const g of [{ x_mm: 'a', y_mm: 0 }, { x_mm: 0 }, { x_mm: 1e9, y_mm: 0 }, { x_mm: null, y_mm: 1 }]) {
      expect(() => fromProject({ ...base, components: [{ ...base.components[0], ground: g }] })).toThrow(/ground position/);
    }
  });
  it('geometry of a rotated free part has a body box that contains its pins', () => {
    for (const d of Object.values(defs).filter((x) => mountOf(x) !== 'breadboard')) {
      for (const rot of [0, 1, 2, 3]) {
        const g = groundGeom(0, 0, rot, d);
        const r = groundRect(g);
        for (const p of g.pins) expect(p.x >= r.x0 - 1e-9 && p.x <= r.x1 + 1e-9 && p.y >= r.y0 - 1e-9 && p.y <= r.y1 + 1e-9).toBe(true);
        expect(mmOverlap(r, { x0: r.x1, y0: r.y0, x1: r.x1 + 5, y1: r.y1 })).toBe(false);
      }
    }
  });
});
