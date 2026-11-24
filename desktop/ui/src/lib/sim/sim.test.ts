import { describe, expect, it } from 'vitest';
import { ease } from './ease';
import { MockSim } from './mockSim';
import { achievedSpeed } from './sim.svelte';

describe('ease', () => {
  it('approaches the target monotonically and snaps when close', () => {
    let v = 0;
    let prev = 0;
    for (let i = 0; i < 100; i++) {
      v = ease(v, 1, 16);
      expect(v).toBeGreaterThanOrEqual(prev);
      prev = v;
    }
    expect(v).toBe(1);
    expect(ease(1, 0, 16)).toBeLessThan(1);
  });
});

describe('MockSim throughput', () => {
  it('reports requested Mcycles/s, capped by maxMcycles', () => {
    const s = new MockSim();
    s.loadHex('/x/blink_classic_uno.hex');
    s.running = true;
    s.speed = 10;
    expect(s.snapshot().mcycles_per_s).toBe(160);
    s.maxMcycles = 16;
    expect(s.snapshot().mcycles_per_s).toBe(16);
    expect(s.snapshot().mcycles_per_s / 16).toBe(1); // achieved speed shown by the status bar
  });
});

describe('MockSim', () => {
  it('toggles D13 with simulated time and speed', () => {
    const s = new MockSim();
    s.loadHex('/x/blink_classic_uno.hex');
    s.applySchematic({ components: [{ id: 'led1', component: 'led' }] });
    s.running = true;
    expect(s.snapshot().pins[13].level).toBe(true);
    s.seek(1.5);
    expect(s.snapshot().pins[13].level).toBe(false);
    s.seek(0.5);
    const on = s.snapshot();
    expect(on.pins[13].level).toBe(true);
    expect(on.board_leds.l).toBe(true);
    expect(on.leds).toEqual([{ id: 'led1', brightness: 1 }]);
    s.seek(0);
    s.speed = 10;
    for (let i = 0; i < 20; i++) s.tick(0.033);
    expect(s.simSeconds).toBeCloseTo(6.6, 5);
  });
  it('does not advance while stopped and prints serial for serial_hello', () => {
    const s = new MockSim();
    s.loadHex('/x/serial_hello_uno.hex');
    s.tick(1);
    expect(s.simSeconds).toBe(0);
    s.running = true;
    s.tick(1.2);
    const chunk = s.snapshot().serial[0];
    expect(new TextDecoder().decode(new Uint8Array(chunk.bytes))).toContain('Hello from Pinboard');
  });
});

describe('achievedSpeed', () => {
  it('divides Mcycles/s by the clock in MHz', () => {
    expect(achievedSpeed(true, 8, 16_000_000)).toBe(0.5);
    expect(achievedSpeed(true, 16, 8_000_000)).toBe(2);
    expect(achievedSpeed(false, 16, 16_000_000)).toBeNull();
    expect(achievedSpeed(true, 0, 16_000_000)).toBeNull();
  });
});
