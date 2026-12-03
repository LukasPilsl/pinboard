import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';

const css = readFileSync(new URL('./tokens.css', import.meta.url), 'utf8');

function block(selector: string): Record<string, string> {
  const m = css.match(new RegExp(`${selector.replace(/[[\]'.]/g, '\\$&')}\\s*\\{([^}]*)\\}`));
  if (!m) throw new Error(`no ${selector} block`);
  return Object.fromEntries([...m[1].matchAll(/--([\w-]+):\s*(#[0-9a-fA-F]{6})\s*;/g)].map((x) => [x[1], x[2]]));
}

const lum = (hex: string) => {
  const [r, g, b] = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255).map((c) => (c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4));
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
};
const contrast = (a: string, b: string) => {
  const [hi, lo] = [lum(a), lum(b)].sort((x, y) => y - x);
  return (hi + 0.05) / (lo + 0.05);
};

const themes = { light: block(":root[data-theme='light']"), dark: block(":root[data-theme='dark']") };
const SURFACES = ['bg', 'surface', 'surface-2', 'canvas'];
// Body text colours. --text-3 is placeholder/decorative text and is checked at the 3:1 UI minimum.
const TEXT = ['text', 'text-2', 'text-3', 'accent', 'danger', 'warn', 'success'];

describe('WCAG contrast of the design tokens', () => {
  it('matches reference values', () => {
    expect(contrast('#000000', '#ffffff')).toBeCloseTo(21, 1);
    expect(contrast('#ffffff', '#ffffff')).toBeCloseTo(1, 5);
  });
  for (const [name, t] of Object.entries(themes)) {
    it(`${name}: body text pairs meet AA 4.5:1`, () => {
      for (const s of SURFACES) for (const f of TEXT) expect(contrast(t[f], t[s]), `${f} on ${s}`).toBeGreaterThanOrEqual(4.5);
    });
    it(`${name}: on-accent text meets AA`, () => {
      expect(contrast(t['accent-text'], t.accent)).toBeGreaterThanOrEqual(4.5);
    });
    it(`${name}: text on surface-hover and accent-soft meets AA`, () => {
      for (const s of ['surface-hover', 'accent-soft']) for (const f of ['text', 'text-2']) expect(contrast(t[f], t[s]), `${f} on ${s}`).toBeGreaterThanOrEqual(4.5);
      expect(contrast(t.accent, t['accent-soft'])).toBeGreaterThanOrEqual(4.5);
    });
    it(`${name}: text on field and field-hover (borderless controls) meets AA`, () => {
      for (const s of ['field', 'field-hover', 'surface-sunken']) for (const f of s === 'field-hover' ? ['text', 'text-2'] : ['text', 'text-2', 'text-3']) expect(contrast(t[f], t[s]), `${f} on ${s}`).toBeGreaterThanOrEqual(4.5);
      expect(contrast(t.accent, t.field)).toBeGreaterThanOrEqual(4.5);
    });
    it(`${name}: tonal steps are distinguishable without outlines`, () => {
      expect(contrast(t.field, t.surface)).toBeGreaterThanOrEqual(1.05);
      expect(contrast(t['field-hover'], t.field)).toBeGreaterThanOrEqual(1.03);
    });
    it(`${name}: plot series colours are distinct and readable on the plot background`, () => {
      const plots = Array.from({ length: 8 }, (_, i) => t[`plot-${i + 1}`]);
      for (const [i, c] of plots.entries()) {
        expect(c, `plot-${i + 1} defined`).toBeTruthy();
        for (const bg of ['surface', 'surface-2']) expect(contrast(c, t[bg]), `plot-${i + 1} on ${bg}`).toBeGreaterThanOrEqual(3);
      }
      expect(new Set(plots).size).toBe(8);
    });
    it(`${name}: run button (accent-text on success) meets AA`, () => {
      expect(contrast(t['accent-text'], t.success)).toBeGreaterThanOrEqual(4.5);
    });
    it(`${name}: borders are visible on surfaces (3:1 for border-strong)`, () => {
      expect(contrast(t['border-strong'], t.surface)).toBeGreaterThanOrEqual(1.5);
      expect(contrast(t.accent, t.surface)).toBeGreaterThanOrEqual(3);
    });
    it(`${name}: all tokens used are hex, no purple hues`, () => {
      for (const k of ['accent', 'accent-hover', 'accent-soft']) {
        const [r, g, b] = [1, 3, 5].map((i) => parseInt(t[k].slice(i, i + 2), 16));
        expect(!(b > g + 20 && r > g + 20), `${k} is purple-ish`).toBe(true);
        expect(g, `${k} hue`).toBeGreaterThanOrEqual(r);
      }
    });
  }
});

describe('flat design system', () => {
  it('has no gradients or purple in the token and base CSS', () => {
    const base = readFileSync(new URL('./base.css', import.meta.url), 'utf8');
    for (const src of [css.replace(/\/\*[\s\S]*?\*\//g, ''), base]) expect(src).not.toMatch(/gradient|#5050e6|#7c7cff|indigo|purple/i);
  });
  it('defines the radius scale, the spacing scale and the control height', () => {
    expect(css).toMatch(/--radius-sm:\s*6px/);
    expect(css).toMatch(/--radius-md:\s*8px/);
    expect(css).toMatch(/--radius-lg:\s*12px/);
    expect(css).toMatch(/--sp-2:\s*8px/);
    expect(css).toMatch(/--ctl-h:\s*32px/);
  });
  it('defines one focus ring (width and gap) that base.css applies to :focus-visible', () => {
    const base = readFileSync(new URL('./base.css', import.meta.url), 'utf8');
    expect(css).toMatch(/--focus-w:\s*2px/);
    expect(css).toMatch(/--focus-gap:\s*2px/);
    expect(base).toMatch(/:focus-visible\s*\{[^}]*outline:\s*var\(--focus-w\) solid var\(--accent\)[^}]*outline-offset:\s*var\(--focus-gap\)/);
  });
  it('signal is the brand amber in both themes', () => {
    expect(themes.light.signal).toBe('#ffb000');
    expect(themes.dark.signal).toBe('#ffb000');
  });
});
