import { render } from 'svelte/server';
import { describe, expect, it } from 'vitest';
import type { ComponentDef } from '../circuit/types';
import PartArt from '../components/canvas/PartArt.svelte';
import { axialDiode } from './glass-diode';
import { registry } from './registry';

const IDS = ['diode', 'diode-schottky', 'diode-zener'];

const def = (name: string): ComponentDef => ({
  name,
  display_name: name,
  category: 'passive',
  description: '',
  pins: [
    { name: 'anode', x_mm: 0, y_mm: 0 },
    { name: 'cathode', x_mm: 10.16, y_mm: 0 },
  ],
  footprint: { width_mm: 12.7, height_mm: 2.54 },
  behavior: { type: 'diode' },
});

describe('diode art modules', () => {
  it.each(IDS)('%s is registered by file name, with a palette icon and no inputs', (id) => {
    expect(registry.ids).toContain(id);
    expect(registry.has(def(id))).toBe(true);
    const meta = registry.meta(def(id));
    expect(meta.icon).toBeTruthy();
    expect(meta.inputs).toBeUndefined();
    expect(meta.halo).toBeUndefined();
  });

  it.each(IDS)('%s renders its own art at every rotation, not the Fallback', (id) => {
    for (const turns of [0, 1, 2, 3]) {
      const html = render(PartArt, { props: { def: def(id), origin: [0, 0], turns, id: `${id}-1` } }).body;
      expect(html).toContain('data-testid="part-art"');
      expect(html).not.toContain('data-testid="fallback-label"');
      expect(html.match(/data-testid="pin-dot"/g)).toHaveLength(2);
    }
  });

  it('puts the cathode band on the cathode side of the body', () => {
    const pins = [
      { name: 'anode', x: 0 },
      { name: 'cathode', x: 10.16 },
    ];
    const body = { cx: 5.08, cy: 0, w: 12.7, h: 2.54 };
    const right = axialDiode(body, pins);
    expect(right.bandX).toBeGreaterThan(body.cx);
    // Mirrored pins (cathode on the left): the band moves to the left half.
    const left = axialDiode(body, [...pins].reverse().map((p) => ({ ...p, x: 10.16 - p.x })));
    expect(left.bandX).toBeLessThan(body.cx);
  });

  it('keeps the body inside the footprint box, with the lead spanning it', () => {
    const body = { cx: 5.08, cy: 0, w: 12.7, h: 2.54 };
    const g = axialDiode(body, [
      { name: 'anode', x: 0 },
      { name: 'cathode', x: 10.16 },
    ]);
    expect(g.x0).toBeCloseTo(-1.27);
    expect(g.x1).toBeCloseTo(11.43);
    expect(g.bodyY).toBeCloseTo(-1.27);
    expect(g.bodyY + g.bodyH).toBeCloseTo(1.27);
    expect(g.bodyX).toBeGreaterThan(0.62);
    expect(g.bodyX + g.bodyW).toBeLessThan(10.16 - 0.62);
  });
});
