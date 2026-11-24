import { describe, expect, it } from 'vitest';
import { fromProject } from './fromProject';
import { toProject } from '../circuit/wires';
import { initialDoc, isDirty, reduceDoc } from './docState';
import { boardPins } from '../components/canvas/pins';
import { CircuitStore } from '../circuit/store.svelte';
import type { Wire } from '../circuit/types';

const bbs = [{ id: 0, preset: 'full', x: 30, y: 0, rot: 0 }];
const wires: Wire[] = [
  { id: 'w3', a: { kind: 'board', pin: 'GND', slot: 'POWER#6' }, b: { kind: 'hole', bb: 0, hole: 'a3' }, color: 'green', colorSet: true, via: [[10.5, 20], [12, 20]], mid: null },
  { id: 'w9', a: { kind: 'board', pin: 'GND', slot: 'POWER#6' }, b: { kind: 'hole', bb: 0, hole: 'a3' }, color: 'purple', colorSet: true, via: [], mid: { axis: 'x', v: 33.25 } },
  { id: 'w4', a: { kind: 'part', part: 'led1', pin: 'anode' }, b: { kind: 'hole', bb: 0, hole: 'T+0' }, color: 'red', colorSet: true, via: [], mid: null },
];
const state = { board: 'uno', bbs, parts: [], wires };

describe('project round trip', () => {
  it('keeps via, mid, ids, colours and board slots, even for identical endpoints', () => {
    const l = fromProject(JSON.parse(JSON.stringify(toProject(state))));
    expect(l.wires).toEqual(wires);
    expect(l.wires[0].color).not.toBe(l.wires[1].color);
  });
  it('fallback wire ids never collide with restored or duplicate ids', () => {
    const p: any = JSON.parse(JSON.stringify(toProject(state)));
    p.ui.wires[1].id = 'w3'; // duplicate restored id
    p.ui.wires[0].id = 'w2';
    p.ui.wires[2].id = 'w1';
    p.ui.wires[1].id = p.ui.wires[0].id; // both restored ids equal: second must be de-duped
    p.ui.wires.length = 2; // third wire falls back
    const ids = fromProject(p).wires.map((w) => w.id);
    expect(new Set(ids).size).toBe(3);
    expect(ids[0]).toBe('w2');
  });
  it('old files without ui still load', () => {
    const p: any = toProject(state);
    delete p.ui;
    const l = fromProject(p);
    expect(l.wires).toHaveLength(3);
    expect(l.wires.every((w) => w.via.length === 0 && w.mid === null)).toBe(true);
  });
  it('board pin ids are deterministic and unique', () => {
    const data: any = { board: { pins: [], layout: { width_mm: 1, height_mm: 1, headers: [{ name: 'POWER', x_mm: 0, y_mm: 0, pins: ['GND', 'GND', '5V'] }, { name: 'DIGITAL', x_mm: 5, y_mm: 0, pins: ['GND', 'D13'] }] } } };
    const a = boardPins(data).map((p) => p.id);
    expect(boardPins(data).map((p) => p.id)).toEqual(a);
    expect(new Set(a).size).toBe(a.length);
  });
});

describe('wire routing edits mark the project dirty', () => {
  it('moving a waypoint dirties, undo clears', () => {
    const s = new CircuitStore();
    s.bbs = bbs as any;
    s.wires = JSON.parse(JSON.stringify(wires));
    const json = () => JSON.stringify(s.project());
    let doc = reduceDoc(initialDoc, { type: 'loaded', json: json(), scratch: false });
    s.setWireVia('w3', [[11, 20], [12, 20]]);
    doc = reduceDoc(doc, { type: 'edited', json: json() });
    expect(isDirty(doc)).toBe(true);
    s.undo();
    doc = reduceDoc(doc, { type: 'edited', json: json() });
    expect(isDirty(doc)).toBe(false);
  });
});
