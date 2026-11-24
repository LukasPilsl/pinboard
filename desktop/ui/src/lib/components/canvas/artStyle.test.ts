import { describe, expect, it } from 'vitest';
import { readFileSync } from 'node:fs';
import { HOLE_CLEAR, LABEL_CLEAR, gapHole, keepLabel, visiblePads, labelBox, labelSize, labelText, resolveLabel, type Box, type HoleC } from './artStyle';

const hole: HoleC = { x: 20, y: 20, r: 2.3 };
describe('resolveLabel', () => {
  it('leaves a clear label alone', () => {
    const l = { text: 'ICSP', x: 5, y: 5, size: 1.3, rot: 0, end: false };
    expect(resolveLabel(l, [hole], []).label).toEqual(l);
  });
  it('nudges a label off a hole ring', () => {
    const r = resolveLabel({ text: 'ANALOG IN', x: 14, y: 20, size: 1.3, rot: 0, end: false }, [hole], []);
    expect(gapHole(r.box, hole)).toBeGreaterThanOrEqual(HOLE_CLEAR);
  });
  it('nudges along y for rotated labels', () => {
    const r = resolveLabel({ text: 'DIGITAL', x: 20, y: 30, size: 1.3, rot: 90, end: false }, [hole], []);
    expect(r.label.x).toBe(20);
    expect(gapHole(r.box, hole)).toBeGreaterThanOrEqual(HOLE_CLEAR);
  });
  it('keeps clear of other labels', () => {
    const other: Box = { x0: 0, y0: 0, x1: 10, y1: 3 };
    const b = resolveLabel({ text: 'POWER', x: 1, y: 2, size: 1.3, rot: 0, end: false }, [], [other]).box;
    const gap = Math.hypot(Math.max(other.x0 - b.x1, b.x0 - other.x1, 0), Math.max(other.y0 - b.y1, b.y0 - other.y1, 0));
    expect(gap).toBeGreaterThanOrEqual(LABEL_CLEAR);
  });
});

describe('visiblePads: DC jack pads are hidden', () => {
  for (const id of ['mega2560', 'uno']) {
    it(`${id}: only the nine jack pads go, nothing else`, () => {
      const art = JSON.parse(readFileSync(new URL(`../../../../../../boards/${id}/art.json`, import.meta.url), 'utf8'));
      const all = art.layers.filter((l: any) => l.kind === 'copper').flatMap((l: any) => l.shapes);
      const copper = all.filter((s: any) => s.t === 'circle' && s.color === 'pad_gold');
      const shown = visiblePads(all, art.components);
      const jack = art.components.find((c: any) => c.kind === 'dc_jack');
      const hidden = copper.filter((p: any) => !shown.includes(p));
      expect(hidden.length).toBe(9);
      for (const p of hidden) {
        expect(p.x).toBeGreaterThanOrEqual(jack.bbox[0]);
        expect(p.x).toBeLessThanOrEqual(jack.bbox[2]);
        expect(p.y).toBeGreaterThanOrEqual(jack.bbox[1]);
      }
      // Header pads are unaffected (mounting holes are board_fill, not copper).
      expect(shown.length).toBe(copper.length - 9);
      expect(shown.some((p: any) => p.r === 0.711 || p.r === 0.838)).toBe(true);
    });
  }
});

describe('real boards', () => {
  for (const id of ['mega2560', 'uno']) {
    it(`${id}: no label within ${HOLE_CLEAR} mm of a hole`, () => {
      const art = JSON.parse(readFileSync(new URL(`../../../../../../boards/${id}/art.json`, import.meta.url), 'utf8'));
      const holes: HoleC[] = art.layers[0].shapes.filter((s: any) => s.t === 'circle' && s.color === 'pad_gold');
      expect(holes.length).toBeGreaterThan(0);
      const placed: Box[] = [];
      for (const l of art.labels.filter((l: any) => keepLabel(l.text))) {
        const rot = l.rotation_deg === 180 ? 0 : l.rotation_deg;
        const r = resolveLabel({ text: labelText(l.text), x: l.x_mm, y: l.y_mm, size: labelSize(l.size_mm), rot, end: l.rotation_deg === 180 }, holes, placed);
        for (const h of holes) expect(gapHole(labelBox(r.label), h), l.text).toBeGreaterThanOrEqual(HOLE_CLEAR);
        placed.push(r.box);
      }
    });
  }
});
