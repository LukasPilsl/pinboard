import { expect, test, type Page } from '@playwright/test';

// Every part in the Components palette must be placeable where its mount mode says (`[component] mount`):
//  - breadboard (default): on an empty breadboard at rotation 0. The first hole (in layout order) where the real
//    store addPart succeeds is the first-fit position; it must exist.
//  - free: on empty ground, at all four rotations (store.addGroundPart; pin 0 lands on the 2.54 mm grid).
//  - any: both ways.
// hitbox.spec.ts only checks that the app agrees with a grid oracle, which would also pass for a part that fits nowhere.
const BASE = process.env.PB_BASE ?? `http://localhost:${process.env.PB_PORT ?? '4173'}`;

async function open(page: Page) {
  await page.addInitScript(() => localStorage.setItem('pinboard.theme', 'light'));
  await page.goto(BASE);
  await page.getByTestId('board-uno').click();
  await page.getByTestId('board-art').waitFor();
  await page.waitForFunction(() => {
    const s = (window as any).__pinboard;
    return !!s?.ready && s.boardPins.length > 0 && Object.keys(s.defs).length > 0 && Object.keys(s.layouts).length > 0;
  });
  // One empty breadboard (full preset) near the board: the palette is not needed for the placement itself.
  await page.evaluate(() => {
    const s = (window as any).__pinboard;
    s.bbs = [];
    s.addBB('full', 30, 2, 0);
  });
}

test('every palette part is placeable where its mount mode allows (first-fit hole or free ground)', async ({ page }) => {
  await open(page);
  const names = await page.locator('[data-testid^="part-part-"]').evaluateAll((els) =>
    els.map((e) => e.getAttribute('data-testid')!.replace(/^part-part-/, '')),
  );
  // Same filter as ComponentsPanel.svelte `items`: hidden defs and the jumper are not listed.
  const expected = await page.evaluate(
    () =>
      Object.values((window as any).__pinboard.defs).filter((d: any) => !d.hidden && d.name !== 'jumper').length,
  );
  expect(names.length, 'palette entries vs store defs').toBe(expected);
  const result = await page.evaluate(async (ns: string[]) => {
    const s = (window as any).__pinboard;
    const out: Record<string, { mount: string; first: string | null; ground: number[]; tried: number; errors: string[] }> = {};
    for (const n of ns) {
      const mount: string = s.defs[n].mount ?? 'breadboard';
      s.parts = [];
      s.toasts = [];
      let first: string | null = null;
      let tried = 0;
      const errors: string[] = [];
      if (mount !== 'free') {
        for (const h of s.layouts[s.bbs[0].preset].holes) {
          tried++;
          const p = await s.addPart(n, 0, h.id, 0);
          if (p) {
            first = h.id;
            break;
          }
          const t = s.toasts[s.toasts.length - 1]?.text;
          if (t && errors.length < 3) errors.push(`${h.id}: ${t}`);
        }
      }
      s.parts = [];
      // Ground: every rotation on empty ground below the board.
      const ground: number[] = [];
      for (const rot of [0, 1, 2, 3]) {
        const p = s.addGroundPart(n, 25.4, 101.6, rot);
        if (p && [p.ground.x, p.ground.y].every((v: number) => Math.abs(v / 2.54 - Math.round(v / 2.54)) < 1e-9)) ground.push(rot);
        s.parts = [];
      }
      out[n] = { mount, first, ground, tried, errors };
    }
    return out;
  }, names);
  const missing = Object.entries(result)
    .filter(([, r]) => r.mount !== 'free' && r.first === null)
    .map(([n, r]) => `${n} ${r.errors.join(' | ')}`);
  expect(missing, 'parts with no placeable hole on an empty breadboard').toEqual([]);
  const grounded = Object.entries(result).filter(([, r]) => r.mount !== 'breadboard');
  expect(grounded.length, 'free and any parts exist').toBeGreaterThanOrEqual(12);
  for (const [n, r] of grounded) expect(r.ground, `${n} (${r.mount}) stands on empty ground at every rotation`).toEqual([0, 1, 2, 3]);
  // Breadboard-only parts are refused on the ground (the app keeps its 'Drop onto breadboard holes' rule).
  for (const [n, r] of Object.entries(result).filter(([, x]) => x.mount === 'breadboard')) expect(r.ground, n).toEqual([]);
});
