import { expect, test, type Page } from '@playwright/test';

// Every part in the Components palette must be placeable on an empty breadboard at rotation 0. The first hole
// (in layout order) where the real store addPart succeeds is the first-fit position; it must exist for every part.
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

test('every palette part is placeable on an empty breadboard (first-fit hole exists)', async ({ page }) => {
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
    const out: Record<string, { first: string | null; tried: number; errors: string[] }> = {};
    for (const n of ns) {
      s.parts = [];
      s.toasts = [];
      let first: string | null = null;
      let tried = 0;
      const errors: string[] = [];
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
      out[n] = { first, tried, errors };
      s.parts = [];
    }
    return out;
  }, names);
  const missing = Object.entries(result).filter(([, r]) => r.first === null).map(([n, r]) => `${n} ${r.errors.join(' | ')}`);
  expect(missing, 'parts with no placeable hole on an empty breadboard').toEqual([]);
});
