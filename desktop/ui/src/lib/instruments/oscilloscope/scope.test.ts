import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { Target } from '../../circuit/wires';

const HOLD = vi.hoisted(() => (() => {}) as (v: unknown) => void);
const sent = vi.hoisted(() => [] as string[][]);
const pulls = vi.hoisted(() => ({ n: 0, next: null as unknown, args: [] as unknown[][], hold: null as null | ((v: unknown) => void) }));
vi.mock('../../api', () => ({
  simProbeSet: vi.fn(() => Promise.resolve()),
  simTraceSet: vi.fn((p: { key: string }[]) => {
    sent.push(p.map((x) => x.key));
    return Promise.resolve();
  }),
  simTracePull: vi.fn((...a: unknown[]) => {
    pulls.n++;
    pulls.args.push(a);
    if (pulls.hold === HOLD) return new Promise((r) => (pulls.hold = r));
    return Promise.resolve(pulls.next);
  }),
}));

import { instrumentHost } from '../host.svelte';
import { probes } from '../multimeter/probes.svelte';
import { instrumentById } from '../registry';
import '../all';
import type { TracePull } from '../../api';
import { scope } from './scopeState.svelte';

const tgt = (title: string): Target => ({ end: { kind: 'board', pin: title, slot: `h#${title}` }, x: 0, y: 0, title, detail: '', prio: 0 });
/** 1 kHz square wave, 5 V / 0 V, rising at k ms, falling at k + 0.5 ms, as a pull ending at `tEnd`. */
function pull(tEnd: number, o: Partial<TracePull> = {}, ch2 = false): TracePull {
  const t: number[] = [];
  const v: number[] = [];
  const start = Math.max(0, tEnd - 0.1);
  t.push(start);
  v.push(((start * 1000) % 1) < 0.5 ? 5 : 0);
  for (let k = Math.ceil(start * 2000); k / 2000 < tEnd; k++) {
    if (k / 2000 <= start) continue;
    t.push(k / 2000);
    v.push(k % 2 === 0 ? 5 : 0);
  }
  t.push(tEnd);
  v.push(v[v.length - 1]);
  return {
    epoch: 1,
    t_end: tEnd,
    t_start: start,
    unchanged: false,
    channels: [
      { key: 'ch1', t, v },
      ...(ch2 ? [{ key: 'ch2', t, v: v.map((x) => x / 2) }] : []),
    ],
    ...o,
  };
}

beforeEach(() => {
  vi.useFakeTimers();
  instrumentHost.close();
  scope.reset();
  probes.clear('oscilloscope');
  probes.clear();
  probes.setActive(false);
  sent.length = 0;
  pulls.n = 0;
  pulls.args = [];
  pulls.next = null;
  pulls.hold = null;
});

describe('acquisition is gated on open + a placed tip on an enabled channel', () => {
  it('opening without tips sends nothing and never pulls', async () => {
    instrumentHost.open('oscilloscope');
    expect(scope.open).toBe(true);
    expect(scope.active).toBe(false);
    expect(sent.at(-1)?.length ?? 0).toBe(0);
    await vi.advanceTimersByTimeAsync(300);
    expect(pulls.n).toBe(0);
  });

  it('placing a tip starts recording and polling; closing sends an empty list and stops the timer', async () => {
    pulls.next = pull(0.05);
    instrumentHost.open('oscilloscope');
    probes.place('ch1', tgt('D13'));
    expect(sent.at(-1)).toEqual(['ch1']);
    expect(scope.active).toBe(true);
    await vi.advanceTimersByTimeAsync(100);
    expect(pulls.n).toBeGreaterThan(1);
    expect(scope.frame).not.toBeNull();
    instrumentHost.close();
    expect(sent.at(-1)).toEqual([]);
    expect(scope.frame).toBeNull();
    const n = pulls.n;
    await vi.advanceTimersByTimeAsync(300);
    expect(pulls.n).toBe(n);
    // Reopening restores the tip and records again.
    instrumentHost.open('oscilloscope');
    expect(probes.ch1?.title).toBe('D13');
    expect(sent.at(-1)).toEqual(['ch1']);
  });

  it('a disabled channel is not recorded; both tips send both keys; removing a tip drops it', () => {
    instrumentHost.open('oscilloscope');
    probes.place('ch1', tgt('D13'));
    probes.place('ch2', tgt('D9'));
    expect(sent.at(-1)).toEqual(['ch1', 'ch2']);
    scope.setEnabled(0, false);
    expect(sent.at(-1)).toEqual(['ch2']);
    scope.setEnabled(1, false);
    expect(sent.at(-1)).toEqual([]);
    expect(scope.active).toBe(false);
    scope.setEnabled(0, true);
    expect(sent.at(-1)).toEqual(['ch1']);
    probes.remove('ch1');
    expect(sent.at(-1)).toEqual([]);
  });

  it('edits made while closed never reach the engine', () => {
    probes.place('ch1', tgt('D13')); // tray -> node while closed (state only)
    expect(sent.length).toBe(0);
    instrumentHost.open('oscilloscope');
    expect(sent.at(-1)).toEqual(['ch1']);
  });

  it('opening the multimeter closes the scope and hands the overlay over', () => {
    instrumentHost.open('oscilloscope');
    probes.place('ch1', tgt('D13'));
    instrumentHost.open('multimeter');
    expect(scope.open).toBe(false);
    expect(sent.at(-1)).toEqual([]);
    expect(probes.owner).toBe('multimeter');
    expect(instrumentById('oscilloscope')?.label).toBe('Oscilloscope');
  });

  it('asks for a window of twice the screen span at the screen width', async () => {
    pulls.next = pull(0.05);
    instrumentHost.open('oscilloscope');
    probes.place('ch1', tgt('D13'));
    await vi.advanceTimersByTimeAsync(40);
    expect(pulls.args[0]).toEqual([2 * 10 * 5e-3, 340, null]);
  });
});

describe('trigger modes', () => {
  const open = () => {
    instrumentHost.open('oscilloscope');
    probes.place('ch1', tgt('D13'));
    scope.setTimeDiv(1e-3); // span 10 ms, trigger point at 1 ms
  };

  it('Auto: a trigger aligns the frame (trigger one division in), no trigger free-runs', () => {
    open();
    scope.apply(pull(0.0505)); // rising edges at every whole ms
    expect(scope.frame?.triggered).toBe(true);
    const f = scope.frame!;
    expect(f.tTrig! * 1000).toBeCloseTo(Math.round(f.tTrig! * 1000), 6);
    expect(f.left).toBeCloseTo(f.tTrig! - 0.001, 9);
    expect(f.tTrig!).toBeLessThanOrEqual(0.0505 - 0.009 + 1e-9); // room for the post-trigger part
    scope.setSrc(1); // CH2 has no data
    expect(scope.frame?.triggered).toBe(false);
    expect(scope.frame?.left).toBeCloseTo(0.0405, 9);
  });

  it('level and edge move the trigger point', () => {
    open();
    scope.apply(pull(0.0505));
    const rise = scope.frame!.tTrig!;
    scope.setEdge('falling');
    const fall = scope.frame!.tTrig!;
    expect(fall * 1000 % 1).toBeCloseTo(0.5, 6);
    expect(fall).not.toBe(rise);
    scope.setLevel(9); // above the signal: no crossing
    expect(scope.frame?.triggered).toBe(false);
  });

  it('Normal: no trigger keeps the last triggered frame', () => {
    open();
    scope.apply(pull(0.0505));
    scope.setMode('normal');
    const kept = scope.frame!;
    expect(kept.triggered).toBe(true);
    scope.setLevel(9);
    expect(scope.frame?.tTrig).toBe(kept.tTrig);
    expect(scope.status).toBe('trig');
  });

  it('Normal with nothing captured yet shows nothing and waits', () => {
    open();
    scope.setMode('normal');
    scope.setLevel(9);
    scope.apply(pull(0.0505));
    expect(scope.frame).toBeNull();
    expect(scope.status).toBe('wait');
  });

  it('Single: ignores edges before arming, captures the first one after, then stops', () => {
    open();
    scope.apply(pull(0.0305));
    scope.setMode('single');
    expect(scope.armed).toBe(true);
    expect(scope.status).toBe('armed');
    scope.apply(pull(0.0305)); // nothing new after the arm time
    expect(scope.armed).toBe(true);
    scope.apply(pull(0.0425));
    expect(scope.armed).toBe(false);
    expect(scope.running).toBe(false);
    expect(scope.status).toBe('stop');
    const t = scope.frame!.tTrig!;
    expect(t).toBeGreaterThan(0.0305); // first edge after arming
    expect(t).toBeLessThan(0.0325);
    // Re-arm captures again.
    scope.arm();
    expect(scope.armed && scope.running).toBe(true);
    scope.apply(pull(0.0425)); // the first pull after arming only fixes the arm time
    scope.apply(pull(0.06));
    expect(scope.frame!.tTrig!).toBeGreaterThan(0.0425);
  });

  it('Single: the arm time is the engine time at the next pull, not a stale cache (edges while stopped do not count)', () => {
    open();
    scope.apply(pull(0.0305));
    scope.arm(); // cache still says 0.0305, but the engine has since run on
    scope.apply(pull(0.0425)); // this pull contains an edge at ~0.031, which predates the arm
    expect(scope.armed).toBe(true);
    scope.apply(pull(0.06));
    expect(scope.armed).toBe(false);
    expect(scope.frame!.tTrig!).toBeGreaterThan(0.0425);
  });

  it('Single: a pull requested before arming and returned after it is ignored (no pre-click arm time)', async () => {
    open();
    pulls.next = pull(0.0305);
    pulls.hold = HOLD; // the next pull stays in flight
    const inFlight = scope.tick();
    scope.setMode('single'); // arm while that pull is outstanding
    pulls.hold!(pull(0.0425)); // late reply: its t_end predates the click
    await inFlight;
    expect(scope.armed).toBe(true);
    pulls.hold = null;
    pulls.next = pull(0.0505); // a pull requested after arming fixes the arm time
    await scope.tick();
    expect(scope.armed).toBe(true); // the 0.043 edge predates that arm time
    pulls.next = pull(0.07);
    await scope.tick();
    expect(scope.armed).toBe(false);
    expect(scope.frame!.tTrig!).toBeGreaterThan(0.0505);
  });
});

describe('Run / Stop and reset', () => {
  it('Stop freezes the display and stops pulling; Run resumes', async () => {
    pulls.next = pull(0.05);
    instrumentHost.open('oscilloscope');
    probes.place('ch1', tgt('D13'));
    await vi.advanceTimersByTimeAsync(40);
    const f = scope.frame;
    expect(f).not.toBeNull();
    scope.toggleRun();
    expect(scope.status).toBe('stop');
    const n = pulls.n;
    pulls.next = pull(0.2);
    await vi.advanceTimersByTimeAsync(200);
    expect(pulls.n).toBe(n);
    expect(scope.frame).toBe(f);
    scope.toggleRun();
    await vi.advanceTimersByTimeAsync(40);
    expect(scope.frame).not.toBe(f);
    expect(scope.tEnd).toBeCloseTo(0.2, 9);
  });

  it('a new epoch (sim reset) clears the old display; an unchanged pull keeps it', async () => {
    pulls.next = pull(0.05);
    instrumentHost.open('oscilloscope');
    probes.place('ch1', tgt('D13'));
    await vi.advanceTimersByTimeAsync(40);
    const f = scope.frame;
    pulls.next = { epoch: 1, t_end: 0.05, t_start: 0, unchanged: true, channels: [] };
    await vi.advanceTimersByTimeAsync(80);
    expect(scope.frame).toBe(f);
    scope.apply({ epoch: 2, t_end: 0.001, t_start: 0, unchanged: false, channels: [{ key: 'ch1', t: [0, 0.001], v: [0, 0] }] });
    expect(scope.frame).not.toBe(f);
    expect(scope.tEnd).toBeCloseTo(0.001, 9);
    expect(scope.frame!.left).toBe(0);
  });

  it('changing time/div re-pulls a window of the new size', async () => {
    pulls.next = pull(0.05);
    instrumentHost.open('oscilloscope');
    probes.place('ch1', tgt('D13'));
    await vi.advanceTimersByTimeAsync(40);
    scope.setTimeDiv(2e-3);
    await vi.advanceTimersByTimeAsync(40);
    expect(pulls.args.at(-1)).toEqual([2 * 10 * 2e-3, 340, null]);
    expect(scope.frame?.span).toBeCloseTo(0.02, 9);
  });

  it('readouts come from the displayed window of the trigger source', () => {
    instrumentHost.open('oscilloscope');
    probes.place('ch1', tgt('D13'));
    scope.setTimeDiv(1e-3);
    scope.apply(pull(0.0505));
    const r = scope.readout!;
    expect(r.stats?.vmax).toBe(5);
    expect(r.stats?.vmin).toBe(0);
    expect(r.timing?.freq).toBeCloseTo(1000, 0);
    expect(r.timing?.duty).toBeCloseTo(0.5, 2);
  });
});