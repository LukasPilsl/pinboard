import { mkdirSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { render } from 'svelte/server';
import { createServer } from 'vite';
import { describe, expect, it } from 'vitest';
import type { ComponentDef } from '../circuit/types';
import { clickValue, dragValue, pickInput } from '../components/canvas/gestures';
import PartArt from '../components/canvas/PartArt.svelte';
import { registry } from './registry';
import type { InputDef } from './types';

const def = (name: string, type = name): ComponentDef => ({
  name,
  display_name: name,
  category: 'test',
  description: '',
  pins: [{ name: 'a', x_mm: 0, y_mm: 0 }],
  footprint: { width_mm: 2, height_mm: 2 },
  behavior: { type },
});

describe('part registry', () => {
  it('registers every part module in the folder by file name and keeps Fallback out of the ids', () => {
    const dir = fileURLToPath(new URL('.', import.meta.url));
    const expected = readdirSync(dir)
      .filter((f) => f.endsWith('.svelte') && f !== 'Fallback.svelte')
      .map((f) => f.replace(/\.svelte$/, ''))
      .sort();
    expect(expected.length).toBeGreaterThan(0);
    expect(registry.ids).toEqual(expected);
  });

  it('looks up by component name, then behavior type, then Fallback', () => {
    expect(registry.has(def('led'))).toBe(true);
    expect(registry.has(def('red-led', 'led'))).toBe(true);
    expect(registry.art(def('red-led', 'led'))).toBe(registry.art(def('led')));
    expect(registry.has(def('mystery'))).toBe(false);
    expect(registry.art(def('mystery'))).not.toBe(registry.art(def('led')));
    expect(registry.meta(def('mystery'))).toEqual({});
  });

  it('a part with no module renders the labelled Fallback with its pins', () => {
    const d = { ...def('mystery'), display_name: 'Mystery', pins: [{ name: 'a', x_mm: 0, y_mm: 0 }, { name: 'b', x_mm: 2.54, y_mm: 0 }] };
    const html = render(PartArt, { props: { def: d, origin: [0, 0], turns: 0, id: 'm1' } }).body;
    expect(html).toContain('data-testid="fallback-label"');
    expect(html).toContain('Mystery');
    expect(html.match(/data-testid="pin-dot"/g)).toHaveLength(2);
  });

  it('auto-registers a new art module dropped into src/lib/parts with no other edit', async () => {
    const dir = fileURLToPath(new URL('.', import.meta.url));
    const file = `${dir}zz_tmp_part.svelte`;
    mkdirSync(dir, { recursive: true });
    writeFileSync(
      file,
      `<script module lang="ts">\n  export const part = { inputs: [{ name: 'level', label: 'Level', min: 0, max: 3, default: 1, gesture: 'step' }] };\n</script>\n<rect width="1" height="1" />\n`,
    );
    const vite = await createServer({ configFile: fileURLToPath(new URL('../../../vite.config.ts', import.meta.url)), server: { middlewareMode: true }, appType: 'custom', logLevel: 'silent' });
    try {
      const mod = await vite.ssrLoadModule('/src/lib/parts/registry.ts');
      const r = mod.registry as typeof registry;
      expect(r.ids).toContain('zz_tmp_part');
      expect(r.has(def('zz_tmp_part'))).toBe(true);
      expect(r.meta(def('zz_tmp_part')).inputs?.[0].name).toBe('level');
    } finally {
      await vite.close();
      rmSync(file, { force: true });
    }
  }, 60_000);
});

describe('shipped input descriptors', () => {
  it('pot is a drag-angle on a 3.3 mm knob; pushbutton is a press on the whole body', () => {
    const pot = registry.meta(def('potentiometer')).inputs![0];
    expect([pot.name, pot.gesture, pot.grab?.r]).toEqual(['position', 'drag-angle', 3.3]);
    const btn = registry.meta(def('pushbutton')).inputs![0];
    expect([btn.name, btn.gesture, btn.grab]).toEqual(['pressed', 'press', undefined]);
  });
});

describe('gesture engine', () => {
  const knob: InputDef = { name: 'p', label: 'P', min: 0, max: 1, default: 0.5, gesture: 'drag-angle', grab: { r: 3 } };
  const press: InputDef = { name: 'pressed', label: 'B', min: 0, max: 1, default: 0, gesture: 'press' };

  it('grabs inside the region only, and press only while running', () => {
    expect(pickInput([knob], [0, 0], 2, 0, false)).toBe(knob);
    expect(pickInput([knob], [0, 0], 3.5, 0, false)).toBeNull();
    expect(pickInput([press], [0, 0], 0, 0, false)).toBeNull();
    expect(pickInput([press], [0, 0], 0, 0, true)).toBe(press);
  });

  it('drag-angle: right/up raises, left/down lowers, clamped to the range', () => {
    expect(dragValue(knob, 0.5, 30, 0)).toBeCloseTo(0.7);
    expect(dragValue(knob, 0.5, 0, 30)).toBeCloseTo(0.3);
    expect(dragValue(knob, 0.5, 1000, 0)).toBe(1);
    expect(dragValue({ ...knob, min: 10, max: 20 }, 15, 15, 0)).toBeCloseTo(16);
  });

  it('drag-linear ignores vertical travel', () => {
    expect(dragValue({ ...knob, gesture: 'drag-linear' }, 0.5, 0, 90)).toBe(0.5);
  });

  it('toggle flips and step wraps', () => {
    const t: InputDef = { ...knob, gesture: 'toggle', default: 0 };
    expect(clickValue(t, 0)).toBe(1);
    expect(clickValue(t, 1)).toBe(0);
    const s: InputDef = { ...knob, gesture: 'step', min: 0, max: 2, step: 1, default: 0 };
    expect([0, 1, 2].map((v) => clickValue(s, v))).toEqual([1, 2, 0]);
  });
});
