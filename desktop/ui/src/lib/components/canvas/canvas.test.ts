import { describe, expect, it } from 'vitest';
import { readFileSync } from 'node:fs';
import { parse } from 'smol-toml';
import type { BoardData } from '../../board';
import { fitRect, gridPitch, toScreen, toWorld, zoomAt } from './viewport';
import { tipPlacement } from './tipPlacement';
import { boardPins, pinAt } from './pins';

const load = (id: string): BoardData => ({
  id,
  board: parse(readFileSync(`../../boards/${id}/board.toml`, 'utf8')) as any,
  art: JSON.parse(readFileSync(`../../boards/${id}/art.json`, 'utf8')),
});

describe('viewport', () => {
  it('round-trips world and screen', () => {
    const v = { x: 30, y: -12, k: 7.5 };
    const [sx, sy] = toScreen(v, 10, 20);
    const [wx, wy] = toWorld(v, sx, sy);
    expect(wx).toBeCloseTo(10);
    expect(wy).toBeCloseTo(20);
  });
  it('zoom keeps the point under the cursor fixed', () => {
    const v = { x: 100, y: 50, k: 4 };
    const before = toWorld(v, 321, 222);
    const after = toWorld(zoomAt(v, 321, 222, 1.7), 321, 222);
    expect(after[0]).toBeCloseTo(before[0]);
    expect(after[1]).toBeCloseTo(before[1]);
  });
  it('clamps zoom', () => {
    expect(zoomAt({ x: 0, y: 0, k: 1 }, 0, 0, 1e9).k).toBe(400);
    expect(zoomAt({ x: 0, y: 0, k: 1 }, 0, 0, 1e-9).k).toBe(0.5);
  });
  it('fit centres the rect', () => {
    const v = fitRect([0, 0, 100, 50], 1000, 600, 50);
    expect(v.k).toBeCloseTo(9);
    expect(toScreen(v, 50, 25)[0]).toBeCloseTo(500);
    expect(toScreen(v, 50, 25)[1]).toBeCloseTo(300);
  });
  it('grid pitch keeps dots at a readable spacing', () => {
    for (const k of [0.6, 3, 12, 80, 400]) {
      const px = gridPitch(k) * k;
      expect(px).toBeGreaterThanOrEqual(14);
      expect(px).toBeLessThanOrEqual(56);
    }
  });
});

describe('pins', () => {
  it('uno has 14 digital + 6 analog pins; mega has 86 header pins', () => {
    expect(boardPins(load('mega2560'))).toHaveLength(86);
    const uno = boardPins(load('uno'));
    expect(uno.filter((p) => /^D\d+$/.test(p.name))).toHaveLength(14);
    expect(uno.filter((p) => /^A\d$/.test(p.name))).toHaveLength(6);
  });
  for (const id of ['uno', 'mega2560']) {
    it(`${id}: every pin sits on an art pad`, () => {
      const d = load(id);
      const pads = d.art.layers.flatMap((l) => l.shapes).filter((s) => s.t === 'circle' && s.color === 'pad_gold');
      for (const p of boardPins(d)) {
        const near = pads.some((s) => Math.hypot(s.x - p.x, s.y - p.y) < 0.1);
        expect(near, `${p.name} at ${p.x},${p.y}`).toBe(true);
      }
    });
  }
  it('hit-tests and describes D13 on the Mega', () => {
    const pins = boardPins(load('mega2560'));
    const d13 = pins.find((p) => p.name === 'D13')!;
    expect(d13.detail).toBe('PB7 / PWM T0A / LED_BUILTIN');
    expect(pinAt(pins, d13.x + 0.5, d13.y - 0.4)).toBe(d13);
    expect(pinAt(pins, -50, -50)).toBeNull();
  });
  it('uno D13 is SCK', () => {
    const d13 = boardPins(load('uno')).find((p) => p.name === 'D13')!;
    expect(d13.detail).toContain('SCK');
  });
  it('analog pins show the port and ADC channel', () => {
    const a0 = boardPins(load('uno')).find((p) => p.name === 'A0')!;
    expect(a0.title).toBe('A0');
    expect(a0.detail).toBe('PC0 / ADC0');
  });
  it('SDA/SCL headers alias A4/A5 on the Uno', () => {
    const pins = boardPins(load('uno'));
    expect(pins.find((p) => p.name === 'SDA')!.detail).toMatch(/^= A4 \/ PC4/);
    expect(pins.find((p) => p.name === 'SCL')!.detail).toMatch(/^= A5 \/ PC5/);
  });
});

describe('tip placement', () => {
  const box = { w: 400, h: 300 };
  const tip = { w: 120, h: 40 };
  it('sits right of and below the cursor when there is room', () => {
    expect(tipPlacement([100, 100], [14, 16], box, tip)).toEqual({ left: 114, top: 116 });
  });
  it('flips left of the cursor near the right edge', () => {
    // 350 + 14 + 120 + 8 > 400, so the tip goes to 350 - 14 - 120 = 216.
    expect(tipPlacement([350, 100], [14, 16], box, tip).left).toBe(216);
  });
  it('flips above the cursor near the bottom edge', () => {
    // 280 + 16 + 40 + 8 > 300, so the tip goes to 280 - 16 - 40 = 224.
    expect(tipPlacement([100, 280], [14, 16], box, tip).top).toBe(224);
  });
  it('stays inside the canvas at the bottom-right corner', () => {
    const p = tipPlacement([395, 295], [14, 16], box, tip);
    expect(p.left + tip.w).toBeLessThanOrEqual(box.w - 8);
    expect(p.top + tip.h).toBeLessThanOrEqual(box.h - 8);
  });
  it('never goes past the left or top margin', () => {
    expect(tipPlacement([0, 0], [14, 16], box, tip)).toEqual({ left: 14, top: 16 });
    const q = tipPlacement([5, 5], [-200, -200], box, tip);
    expect(q.left).toBeGreaterThanOrEqual(8);
    expect(q.top).toBeGreaterThanOrEqual(8);
  });
});
