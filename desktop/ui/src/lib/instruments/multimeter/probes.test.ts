import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { Target } from '../../circuit/wires';

const sent = vi.hoisted(() => [] as { key: string; node: unknown }[][]);
vi.mock('../../api', () => ({
  simProbeSet: vi.fn((p: { key: string; node: unknown }[]) => {
    sent.push(p);
    return Promise.resolve();
  }),
}));

import { setProbeHost } from './host';
import { probeKey } from './measure';
import { probes } from './probes.svelte';
import { instrumentHost } from '../host.svelte';
import { instrumentById } from '../registry';
import '../all';

const tgt = (title: string, x = 0, y = 0): Target => ({ end: { kind: 'board', pin: title, slot: `h#${title}` }, x, y, title, detail: '', prio: 0 });
const D13 = tgt('D13');
const GND = tgt('GND');
const keys = (i = sent.length - 1) => sent[i].map((p) => p.key);

beforeEach(() => {
  instrumentHost.close();
  probes.clear();
  probes.setActive(false);
  probes.panelRect = null;
  setProbeHost(null);
  sent.length = 0;
});

describe('probe store', () => {
  it('attaches, moves and removes probes, asking the engine only while active', () => {
    probes.setActive(true);
    expect(sent.at(-1)).toEqual([]);
    probes.place('plus', D13);
    expect(keys()).toEqual([probeKey(D13.end)]);
    probes.place('minus', GND);
    expect(keys()).toEqual([probeKey(D13.end), probeKey(GND.end)]);
    probes.place('plus', tgt('D12')); // move
    expect(keys()).toEqual([probeKey(tgt('D12').end), probeKey(GND.end)]);
    probes.remove('plus');
    expect(keys()).toEqual([probeKey(GND.end)]);
    expect(probes.plus).toBeNull();
  });

  it('two probes on one node send one request', () => {
    probes.setActive(true);
    probes.place('plus', GND);
    probes.place('minus', { ...GND, end: { kind: 'board', pin: 'GND', slot: 'other#1' } });
    expect(keys()).toEqual(['{"BoardPin":"GND"}']);
  });

  it('is only active while open: closing sends an empty list, keeps positions, reopening restores them', () => {
    probes.setActive(true);
    probes.place('plus', D13);
    probes.place('minus', GND);
    probes.setActive(false);
    expect(sent.at(-1)).toEqual([]);
    expect(probes.requests()).toEqual([]);
    expect(probes.plus?.title).toBe('D13'); // restored later
    const n = sent.length;
    probes.place('plus', tgt('D9')); // edits while closed never reach the engine
    probes.remove('minus');
    expect(sent.length).toBe(n);
    probes.setActive(true);
    expect(keys()).toEqual([probeKey(tgt('D9').end)]);
  });

  it('instrument open/close hooks drive it', () => {
    expect(instrumentById('multimeter')).toBeTruthy();
    instrumentHost.open('multimeter');
    expect(probes.active).toBe(true);
    probes.place('plus', D13);
    instrumentHost.toggle('multimeter');
    expect(probes.active).toBe(false);
    expect(sent.at(-1)).toEqual([]);
    expect(instrumentHost.openId).toBeNull();
    instrumentHost.open('nope');
    expect(instrumentHost.openId).toBeNull();
  });
});

describe('probe drag', () => {
  const canvas = (hit: Target | null) => setProbeHost({ contains: (x) => x >= 100, targetAt: () => hit });
  it('drop on a target places it; hover shows the snap target', () => {
    probes.setActive(true);
    canvas(D13);
    probes.startDrag('plus', 10, 10);
    expect(probes.drag?.hover).toBeNull(); // still outside the canvas
    probes.moveDrag(200, 50);
    expect(probes.drag?.hover?.title).toBe('D13');
    probes.endDrag(200, 50);
    expect(probes.drag).toBeNull();
    expect(probes.plus?.title).toBe('D13');
  });
  it('drop on empty canvas keeps the old place; drop on the panel removes the probe', () => {
    probes.setActive(true);
    probes.place('plus', D13);
    canvas(null);
    probes.startDrag('plus', 150, 50);
    probes.endDrag(300, 300);
    expect(probes.plus?.title).toBe('D13');
    probes.panelRect = () => ({ left: 0, top: 0, right: 250, bottom: 300 });
    canvas(GND);
    probes.startDrag('plus', 150, 50);
    probes.endDrag(120, 100); // over the panel even though the canvas has a target there
    expect(probes.plus).toBeNull();
  });
  it('cancel leaves everything as it was', () => {
    probes.setActive(true);
    probes.place('minus', GND);
    canvas(D13);
    probes.startDrag('minus', 200, 10);
    probes.cancelDrag();
    expect(probes.drag).toBeNull();
    expect(probes.minus?.title).toBe('GND');
  });
  it('closing the instrument cancels a drag in flight', () => {
    probes.setActive(true);
    probes.startDrag('plus', 1, 1);
    probes.setActive(false);
    expect(probes.drag).toBeNull();
  });
});
