import { describe, expect, it, vi } from 'vitest';

// Capture the snapshot listener and control when simStop() resolves.
const h = vi.hoisted(() => ({
  onSnapshot: null as null | ((s: unknown) => void),
  resolveStop: null as null | (() => void),
}));
vi.mock('../api', () => ({
  dialogPickHex: vi.fn(),
  onSimSnapshot: vi.fn((cb: (s: unknown) => void) => {
    h.onSnapshot = cb;
    return Promise.resolve(() => {});
  }),
  simLoadHex: vi.fn(),
  simPause: vi.fn(),
  simReset: vi.fn(),
  simRun: vi.fn(),
  simSetPartInput: vi.fn(),
  simSetSpeed: vi.fn(),
  simStop: vi.fn(() => new Promise<void>((resolve) => (h.resolveStop = resolve))),
  templateLoad: vi.fn(),
}));
vi.mock('../program/serialStore.svelte', () => ({ serial: { start: vi.fn(), clear: vi.fn() } }));

const snap = (cycles: number, brightness: number) => ({
  loaded: true,
  running: cycles > 0,
  cycles,
  sim_seconds: cycles / 16e6,
  speed: 1,
  pins: [],
  leds: [{ id: 'led1', brightness }],
  board_leds: { l: brightness > 0, tx: false, rx: false },
  serial: [],
  error: null,
  circuit_error: null,
  mcycles_per_s: 16,
});

describe('sim store stop', () => {
  it('stop clears LED targets and brightness, and ignores a stale lit snapshot until simStop resolves', async () => {
    const { sim } = await import('./sim.svelte');
    const internals = sim as unknown as { targets: Record<string, number>; brightness: Record<string, number>; stopping: boolean };
    sim.start();

    h.onSnapshot!(snap(1_000_000, 1)); // running, LED lit
    expect(sim.snap?.cycles).toBe(1_000_000);
    expect(internals.targets).toEqual({ led1: 1 });

    const stopped = sim.stop();
    expect(internals.targets).toEqual({});
    expect(internals.brightness).toEqual({});

    // A snapshot emitted before Stop arrives after the click: it must not relight anything.
    h.onSnapshot!(snap(1_100_000, 1));
    expect(sim.snap?.cycles).toBe(1_000_000);
    expect(internals.targets).toEqual({});
    expect(internals.brightness).toEqual({});

    h.resolveStop!();
    await stopped;
    expect(internals.stopping).toBe(false);

    // Reset snapshot after the stop resolves is applied as usual.
    h.onSnapshot!(snap(0, 0));
    expect(sim.snap?.cycles).toBe(0);
    expect(internals.targets).toEqual({ led1: 0 });

    // Live updates resume after the stop.
    h.onSnapshot!(snap(500, 1));
    expect(sim.snap?.cycles).toBe(500);
    expect(internals.targets).toEqual({ led1: 1 });
  });

  it('stores part_outputs from snapshots and clears them on stop and when unloaded', async () => {
    const { sim } = await import('./sim.svelte');
    sim.start();
    h.onSnapshot!({ ...snap(1000, 0), part_outputs: { m1: { rpm: 120 } } });
    expect(sim.partOutputs).toEqual({ m1: { rpm: 120 } });
    h.onSnapshot!(snap(2000, 0)); // field omitted -> empty
    expect(sim.partOutputs).toEqual({});
    h.onSnapshot!({ ...snap(3000, 0), part_outputs: { m1: { rpm: 5 } } });
    const stopped = sim.stop();
    expect(sim.partOutputs).toEqual({});
    h.onSnapshot!({ ...snap(3100, 0), part_outputs: { m1: { rpm: 5 } } }); // stale, ignored
    expect(sim.partOutputs).toEqual({});
    h.resolveStop!();
    await stopped;
    h.onSnapshot!({ ...snap(0, 0), loaded: false, part_outputs: { m1: { rpm: 5 } } });
    expect(sim.partOutputs).toEqual({});
  });
});
