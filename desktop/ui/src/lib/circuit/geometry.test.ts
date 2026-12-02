import { describe, expect, it } from 'vitest';
import {
  PITCH,
  bbFits,
  boardRect,
  checkPlacement,
  freeSpot,
  holeById,
  holeWorld,
  legHoles,
  nearestHole,
  originForCentre,
  partContains,
  partGeom,
  partPinNear,
  resistorBands,
  rotCell,
  rotVec,
  rotatedBB,
  rotationTarget,
  firstFit,
  unrotCell,
  type Layouts,
} from './geometry';
import { mockComponents, mockLayout, mockPresets, mockCircuitCheck, mockPlacementCheck } from './mock';
import type { BB, ComponentDef, Layout, Part } from './types';
import { PIN_DOT_R, localBody, pinHitRadius } from '../components/canvas/partBody';
import { registry } from '../parts/registry';
import { CircuitStore } from './store.svelte';

const layouts: Layouts = Object.fromEntries(mockPresets().map((p) => [p.id, mockLayout(p.id)]));
const defs = Object.fromEntries(mockComponents().map((d) => [d.name, d]));
const ids = (r: ReturnType<typeof legHoles>) => ('holes' in r ? r.holes.map((h) => h.id) : r.error);
const full = layouts.full;

describe('breadboard layout', () => {
  it('has the core hole counts and nets', () => {
    expect(layouts.full.holes).toHaveLength(830);
    expect(layouts.half.holes).toHaveLength(400);
    expect(layouts.mini.holes).toHaveLength(170);
    const net = (id: string) => holeById(full, id)!.net;
    expect(net('a5')).toBe(net('e5'));
    expect(net('e5')).not.toBe(net('f5'));
    expect(net('T+0')).toBe(net('T+49'));
    expect(holeById(layouts.full_split, 'T+0')!.net).not.toBe(holeById(layouts.full_split, 'T+49')!.net);
  });
  it('rotation round-trips and swaps the box', () => {
    for (const q of [0, 1, 2, 3]) {
      const [rx, ry] = rotCell(5, 3, 64, 18, q);
      const [w, h] = q % 2 ? [18, 64] : [64, 18];
      expect(rx).toBeLessThan(w);
      expect(ry).toBeLessThan(h);
      expect(unrotCell(rx, ry, 64, 18, q)).toEqual([5, 3]);
    }
  });
});

describe('leg holes (engine placement tests)', () => {
  it('resistor spans four columns, rotated spans a to e', () => {
    expect(ids(legHoles(full, defs.resistor, 'c5', 0))).toEqual(['c5', 'c9']);
    expect(ids(legHoles(full, defs.resistor, 'a5', 1))).toEqual(['a5', 'e5']);
    expect(ids(legHoles(full, defs.resistor, 'b5', 1))).toBe('pin 2 is off the breadboard');
  });
  it('led rotations', () => {
    expect(ids(legHoles(full, defs.led, 'b3', 0))).toEqual(['b3', 'b4']);
    expect(ids(legHoles(full, defs.led, 'b3', 1))).toEqual(['b3', 'c3']);
    expect(ids(legHoles(full, defs.led, 'b3', 2))).toEqual(['b3', 'b2']);
    expect(ids(legHoles(full, defs.led, 'b3', 3))).toEqual(['b3', 'a3']);
    expect(ids(legHoles(full, defs.led, 'j63', 0))).toBe('pin 2 is off the breadboard');
  });
  it('pushbutton straddles the centre gap', () => {
    expect(ids(legHoles(full, defs.pushbutton, 'e10', 0))).toEqual(['e10', 'f10', 'e12', 'f12']);
    expect(typeof ids(legHoles(full, defs.pushbutton, 'd10', 0))).toBe('string');
  });
});

describe('placement check', () => {
  it('warns when two legs share a strip but still allows it', () => {
    const w = checkPlacement(full, defs.led, 'b3', 1, new Set());
    expect(w.ok).toBe(true);
    expect(w.warning).toContain('LED legs share a strip');
    expect(w.strip).toEqual(['a3', 'b3', 'c3', 'd3', 'e3']);
    expect(checkPlacement(full, defs.led, 'b3', 0, new Set()).warning).toBeNull();
  });
  it('rejects occupied holes and agrees with the command mock', () => {
    const r = checkPlacement(full, defs.led, 'b3', 0, new Set(['b4']));
    expect(r.ok).toBe(false);
    const m = mockPlacementCheck({ preset: 'full', component: 'led', anchor: 'b3', rotation: 0, occupied: ['b4'] });
    expect(m.ok).toBe(false);
  });
  it('circuit check names the part and returns the strip', () => {
    const r = mockCircuitCheck({
      board: 'uno',
      breadboards: [{ id: 0, preset: 'full', x: 30, y: 0, rotation: 0 }],
      parts: [{ id: 'led1', component: 'led', bb: 0, hole: 'b3', rotation: 1 }],
    });
    expect(r.ok).toBe(false);
    expect(r.diagnostics[0].message).toContain('led1: LED legs share a strip');
    expect(r.diagnostics[0].holes).toHaveLength(5);
  });
});

describe('workspace snapping', () => {
  const board = boardRect(68.6, 53.3);
  const bb = (id: number, x: number, y: number, rot = 0): BB => ({ id, preset: 'full', x, y, rot });
  it('rejects overlap with the board and other breadboards, allows touching', () => {
    expect(bbFits(bb(0, 10, 0), layouts, [], board)).toBe(false);
    expect(bbFits(bb(0, board.x1, 0), layouts, [], board)).toBe(true);
    const a = bb(0, 30, 0);
    expect(bbFits(bb(1, 40, 10), layouts, [a], board)).toBe(false);
    expect(bbFits(bb(1, 30, 18), layouts, [a], board)).toBe(true);
    expect(bbFits(a, layouts, [a], board, 0)).toBe(true);
  });
  it('finds a free spot and centres on the cursor', () => {
    const [x, y] = freeSpot('full', 0, layouts, [bb(0, 30, 0)], board);
    expect(bbFits(bb(1, x, y), layouts, [bb(0, 30, 0)], board)).toBe(true);
    const [ox] = originForCentre(100, 50, 'full', 0, layouts);
    expect(ox).toBe(Math.round(100 / PITCH - 32));
  });
  it('rotating keeps the centre', () => {
    const r = rotatedBB(bb(0, 30, 10), full);
    expect(r.rot).toBe(1);
    expect([r.x + 9, r.y + 32]).toEqual([30 + 32, 10 + 9]);
  });
});

/** Independent oracle (plain grid arithmetic, no app code): can every pin of `def` at `rot` land on a distinct hole? */
function gridFits(l: Layout, def: ComponentDef, rot: number): boolean {
  const cells = new Set(l.holes.map((h) => `${h.x},${h.y}`));
  const offs = def.pins.map((p) => {
    let [x, y] = [Math.round((p.x_mm - def.pins[0].x_mm) / PITCH), Math.round((p.y_mm - def.pins[0].y_mm) / PITCH)];
    for (let i = 0; i < rot; i++) [x, y] = [-y, x];
    return [x, y];
  });
  return l.holes.some((h) => {
    const at = offs.map(([dx, dy]) => `${h.x + dx},${h.y + dy}`);
    return new Set(at).size === at.length && at.every((c) => cells.has(c));
  });
}

describe('part body box (art = hit box = footprint)', () => {
  const bbs: BB[] = [{ id: 0, preset: 'full', x: 30, y: 0, rot: 0 }];
  const anchors = ['e30', 'f30', 'd30', 'g30', 'c30', 'h30', 'b30', 'i30'];
  for (const def of Object.values(defs)) {
    it(`${def.name}: box, pins and rotation agree`, () => {
      const body = localBody(def);
      expect([body.w, body.h]).toEqual([def.footprint.width_mm, def.footprint.height_mm]);
      // Placement rule (data-driven): a rotation is checked in full when the app can place the part at it, and the
      // app must refuse it cleanly when it cannot. An independent grid oracle decides which is right.
      expect(firstFit(full, def, 0, anchors), `${def.name} must be placeable at rot 0`).not.toBeNull();
      for (const rot of [0, 1, 2, 3]) {
        const at = firstFit(full, def, rot, anchors);
        expect(at !== null, `${def.name} rot ${rot}: app placement agrees with the grid oracle`).toBe(gridFits(full, def, rot));
        if (at === null) {
          // Refused rotation. With a placeable predecessor, Rotate from it must be refused; with none, the app must not
          // place the part at this rotation at any anchor.
          const prev = firstFit(full, def, (rot + 3) % 4, anchors);
          if (prev !== null) {
            expect(rotationTarget(full, def, prev, (rot + 3) % 4, new Set()), `${def.name} rot ${rot} refused by rotate`).toBeNull();
          } else {
            expect(firstFit(full, def, rot), `${def.name} rot ${rot} not placed at any anchor`).toBeNull();
          }
          continue;
        }
        const g = partGeom({ id: 'x', component: def.name, bb: 0, hole: at, rot, props: {} }, def, bbs, layouts)!;
        expect(g).toBeTruthy();
        // Pins sit at the rotated toml offsets.
        def.pins.forEach((p, i) => {
          const [dx, dy] = rotVec(p.x_mm - def.pins[0].x_mm, p.y_mm - def.pins[0].y_mm, rot);
          expect(g.pins[i].x - g.origin[0]).toBeCloseTo(dx, 1);
          expect(g.pins[i].y - g.origin[1]).toBeCloseTo(dy, 1);
          // Every drawn pin dot lies inside the hit box.
          expect(Math.abs(g.pins[i].x - g.centre[0])).toBeLessThanOrEqual(g.half[0] - PIN_DOT_R + 1e-6);
          expect(Math.abs(g.pins[i].y - g.centre[1])).toBeLessThanOrEqual(g.half[1] - PIN_DOT_R + 1e-6);
        });
        // Box is the footprint, rotated, centred on the local body centre.
        const [ox, oy] = rotVec(body.cx, body.cy, rot);
        expect(g.centre[0] - g.origin[0]).toBeCloseTo(ox);
        expect(g.centre[1] - g.origin[1]).toBeCloseTo(oy);
        const odd = rot % 2 === 1;
        expect(g.half).toEqual([(odd ? body.h : body.w) / 2, (odd ? body.w : body.h) / 2]);
        // Just inside each edge hits, just outside misses.
        const e = 0.05;
        expect(partContains(g, g.centre[0] + g.half[0] - e, g.centre[1])).toBe(true);
        expect(partContains(g, g.centre[0] + g.half[0] + e, g.centre[1])).toBe(false);
        expect(partContains(g, g.centre[0], g.centre[1] - g.half[1] - e)).toBe(false);
      }
    });
  }
  it('pot knob grab circle is concentric with the body and inside it', () => {
    const def = defs.potentiometer;
    const g = partGeom({ id: 'p', component: 'potentiometer', bb: 0, hole: 'e30', rot: 0, props: {} }, def, bbs, layouts)!;
    const POT_KNOB_R = registry.meta(def).inputs![0].grab!.r;
    expect(POT_KNOB_R).toBeLessThanOrEqual(Math.min(...g.half));
    // Body hangs below the pin row, not centred on it.
    expect(g.centre[1]).toBeGreaterThan(g.origin[1] + 3);
    expect(g.pins.every((p) => Math.abs(p.y - g.origin[1]) < 1e-9)).toBe(true);
  });
  it('pin hit radius is at least 10 px at every zoom', () => {
    for (const k of [0.5, 1, 3, 10, 100]) expect(pinHitRadius(k) * k).toBeGreaterThanOrEqual(10 - 1e-9);
    expect(pinHitRadius(400)).toBeCloseTo(1.27);
  });
});

describe('hit testing and part geometry', () => {
  const bbs: BB[] = [
    { id: 0, preset: 'full', x: 30, y: 0, rot: 0 },
    { id: 1, preset: 'half', x: 30, y: 20, rot: 1 },
  ];
  it('nearestHole agrees with holeWorld for every rotation', () => {
    for (const rot of [0, 1, 2, 3]) {
      const list: BB[] = [{ id: 0, preset: 'full', x: 5, y: 5, rot }];
      for (const id of ['a1', 'e30', 'f30', 'j63', 'T+0', 'B-49']) {
        const h = holeById(full, id)!;
        const [x, y] = holeWorld(list[0], full, h);
        expect(nearestHole(list, layouts, x + 0.4, y - 0.3, 1.27)).toMatchObject({ bb: 0, hole: id });
      }
    }
    expect(nearestHole(bbs, layouts, 0, 0, 1.27)).toBeNull();
  });
  it('part pins follow part and breadboard rotation', () => {
    const part: Part = { id: 'r1', component: 'resistor', bb: 0, hole: 'c5', rot: 0, props: {} };
    const g = partGeom(part, defs.resistor, bbs, layouts)!;
    expect(g.pins.map((p) => p.hole)).toEqual(['c5', 'c9']);
    expect(g.pins[1].x - g.pins[0].x).toBeCloseTo(4 * PITCH);
    expect(g.pins[1].y).toBeCloseTo(g.pins[0].y);
    expect(partContains(g, g.centre[0], g.centre[1])).toBe(true);
    expect(partContains(g, g.centre[0], g.centre[1] + 10)).toBe(false);
    expect(partPinNear(g, g.pins[1].x + 0.5, g.pins[1].y, 1.27)?.name).toBe('b');
    // Same part on the rotated breadboard runs along y.
    const g1 = partGeom({ ...part, bb: 1 }, defs.resistor, bbs, layouts)!;
    expect(Math.abs(g1.pins[1].x - g1.pins[0].x)).toBeCloseTo(0);
    expect(Math.abs(g1.pins[1].y - g1.pins[0].y)).toBeCloseTo(4 * PITCH);
    expect(partGeom({ ...part, bb: 9 }, defs.resistor, bbs, layouts)).toBeNull();
  });
});

describe('rotation respects occupancy', () => {
  const def = defs.resistor;
  const rot1Footprint = (anchor: string) => {
    const r = legHoles(full, def, anchor, 1);
    if (!('holes' in r)) throw new Error(`rot 1 footprint at ${anchor}: ${r.error}`);
    return r.holes.map((h) => h.id);
  };

  it('rotationTarget is null when the rotated footprint is occupied', () => {
    expect(rotationTarget(full, def, 'e30', 0, new Set())).not.toBeNull();
    const occupied = new Set(rot1Footprint('e30'));
    expect(occupied.size).toBe(2);
    expect(rotationTarget(full, def, 'e30', 0, occupied)).toBeNull();
  });

  it('the store refuses Rotate on that part and leaves it unchanged', () => {
    const s = new CircuitStore();
    s.layouts = layouts;
    s.defs = defs;
    s.bbs = [{ id: 0, preset: 'full', x: 30, y: 0, rot: 0 }];
    // r1 at e30 (rot 0) would need g30 at rot 1; r2 at g30 (rot 0) occupies it.
    s.parts = [
      { id: 'r1', component: 'resistor', bb: 0, hole: 'e30', rot: 0, props: {} },
      { id: 'r2', component: 'resistor', bb: 0, hole: 'g30', rot: 0, props: {} },
    ];
    expect(rot1Footprint('e30')).toContain('g30');
    const before = JSON.stringify(s.partById('r1'));
    expect(s.rotatePart('r1')).toBe(false);
    expect(JSON.stringify(s.partById('r1'))).toBe(before);
    expect(s.toasts.at(-1)?.text).toContain('no room to rotate');
  });
});

describe('wires follow parts through rotation', () => {
  it('after Rotate every part-pin wire end sits on the rotated pin', () => {
    const anchors = ['e30', 'f30', 'd30', 'g30', 'c30', 'h30', 'b30', 'i30'];
    const ends = layouts.full.holes.slice(-8); // far-away holes for the other end of each wire
    let rotations = 0;
    let moved = 0;
    for (const def of Object.values(defs)) {
      const at = firstFit(full, def, 0, anchors);
      expect(at, `${def.name} must be placeable at rot 0`).not.toBeNull();
      const s = new CircuitStore();
      s.layouts = layouts;
      s.defs = defs;
      s.bbs = [{ id: 0, preset: 'full', x: 30, y: 0, rot: 0 }];
      s.parts = [{ id: 'p', component: def.name, bb: 0, hole: at!, rot: 0, props: {} }];
      const pinNames = s.geom(s.partById('p')!)!.pins.map((p) => p.name);
      s.wires = pinNames.map((pin, i) => ({
        id: `w${i}`,
        a: { kind: 'part', part: 'p', pin },
        b: { kind: 'hole', bb: 0, hole: ends[i % ends.length].id },
        color: 'red',
        colorSet: true,
        via: [],
        mid: null,
      }));
      for (let turn = 0; turn < 3; turn++) {
        const before = s.wires.map((w) => s.endMm(w.a));
        if (s.rotatePart('p')) rotations++;
        const g = s.geom(s.partById('p')!)!;
        s.wires.forEach((w, i) => {
          const pin = g.pins.find((x) => x.name === (w.a as { pin: string }).pin)!;
          expect(s.endMm(w.a), `${def.name} turn ${turn} wire ${w.id} follows pin ${pin.name}`).toEqual([pin.x, pin.y]);
          if (before[i] && (before[i]![0] !== pin.x || before[i]![1] !== pin.y)) moved++;
        });
      }
    }
    expect(rotations, 'some part rotated').toBeGreaterThan(0);
    expect(moved, 'some wire end moved with its pin').toBeGreaterThan(0);
  });
});

describe('resistor colour code', () => {
  it('220 ohm is red red brown, 4.7k yellow violet red, 10k brown black orange', () => {
    expect(resistorBands(220)).toEqual(['red', 'red', 'brown']);
    expect(resistorBands(4700)).toEqual(['yellow', 'violet', 'red']);
    expect(resistorBands(10000)).toEqual(['brown', 'black', 'orange']);
    expect(resistorBands(4.7)).toEqual(['yellow', 'violet', 'gold']);
    expect(resistorBands(0)).toBeNull();
  });
});
