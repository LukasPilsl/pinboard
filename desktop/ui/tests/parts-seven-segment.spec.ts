import { expect, test, type Page } from '@playwright/test';

// 7-segment parts: a mock snapshot (window.__mockSim.partOutputs) says which segments carry current;
// pixel sampling proves exactly those segments are lit, at zoom 1 and 3, and screenshots of '8',
// '0', '7' (and a multiplexed 4-digit display) are saved for both themes.
const BASE = process.env.PB_BASE ?? `http://localhost:${process.env.PB_PORT ?? '4173'}`;
const ANCHORS = ['e30', 'f30', 'd30', 'g30', 'c30', 'h30', 'b30', 'i30'];
const SEGS = ['a', 'b', 'c', 'd', 'e', 'f', 'g', 'dp'] as const;
const DIGITS: Record<string, string[]> = {
  '8': ['a', 'b', 'c', 'd', 'e', 'f', 'g'],
  '0': ['a', 'b', 'c', 'd', 'e', 'f'],
  '7': ['a', 'b', 'c'],
  '2.': ['a', 'b', 'g', 'e', 'd', 'dp'],
};
const DOM_ORDER = ['a', 'g', 'd', 'f', 'e', 'b', 'c', 'dp'] as const;
type P = [number, number];

async function open(page: Page, theme: 'light' | 'dark') {
  await page.addInitScript((t) => localStorage.setItem('pinboard.theme', t), theme);
  await page.goto(BASE);
  await page.getByTestId('board-uno').click();
  await page.getByTestId('board-art').waitFor();
  await page.waitForFunction(() => (window as any).__pinboard?.ready && (window as any).__pinboard.boardPins.length > 0);
  await page.waitForTimeout(300);
  // A template brings the breadboard; its two parts are then cleared.
  await page.getByTestId('menu-button').click();
  await page.getByText('Templates').first().hover();
  await page.getByTestId('menu-template-blink_classic').click();
  await page.waitForFunction(() => (window as any).__pinboard.parts.length === 2);
  await page.evaluate(() => {
    const s = (window as any).__pinboard;
    s.parts = [];
    s.wires = [];
    s.selection = null;
  });
}

async function place(page: Page, name: string) {
  const id = await page.evaluate(
    async ([n, anchors]) => {
      const s = (window as any).__pinboard;
      s.parts = [];
      for (const a of anchors as string[]) {
        const p = await s.addPart(n, 0, a, 0);
        if (p) return p.id as string;
      }
      return null;
    },
    [name, ANCHORS] as const,
  );
  expect(id, `${name} fits somewhere`).toBeTruthy();
  return id!;
}

async function zoomTo(page: Page, at: P, target: number) {
  const zoom = async () => Number(await page.getByTestId('canvas').getAttribute('data-zoom'));
  await page.mouse.move(at[0], at[1]);
  for (let i = 0; i < 60 && Math.abs(Math.log((await zoom()) / target)) > 0.03; i++) {
    const f = Math.log(target / (await zoom()));
    await page.mouse.wheel(0, -Math.max(-400, Math.min(400, f / 0.0018)));
    await page.waitForTimeout(30);
  }
}

/** Zoom to `k` around the part; returns its screen box. */
async function frame(page: Page, id: string, k: number) {
  await page.getByRole('button', { name: 'Fit to view' }).click();
  await page.waitForTimeout(150);
  const art = page.locator(`[data-part="${id}"] [data-testid="part-art"]`);
  const b0 = (await art.boundingBox())!;
  await zoomTo(page, [b0.x + b0.width / 2, b0.y + b0.height / 2], k);
  await page.waitForTimeout(100);
  return (await art.boundingBox())!;
}

const show = (page: Page, id: string, outputs: Record<string, number>) =>
  page.evaluate(
    ([i, o]) => {
      const m = (window as any).__mockSim;
      m.partOutputs = { [i as string]: o };
      m.emit();
    },
    [id, outputs] as const,
  );

/** Mean RGB of a small patch around a screen point (css px), read from a real screenshot. */
async function rgbAt(page: Page, x: number, y: number) {
  const buf = await page.screenshot({ clip: { x: x - 1, y: y - 1, width: 2, height: 2 } });
  return page.evaluate(async (b64) => {
    const bmp = await createImageBitmap(await (await fetch(`data:image/png;base64,${b64}`)).blob());
    const c = new OffscreenCanvas(bmp.width, bmp.height);
    const g = c.getContext('2d')!;
    g.drawImage(bmp, 0, 0);
    const d = g.getImageData(0, 0, bmp.width, bmp.height).data;
    let r = 0, gr = 0, b = 0;
    const n = d.length / 4;
    for (let i = 0; i < d.length; i += 4) (r += d[i]), (gr += d[i + 1]), (b += d[i + 2]);
    return [r / n, gr / n, b / n];
  }, buf.toString('base64'));
}

const centre = async (page: Page, sel: string): Promise<P> => {
  const b = (await page.locator(sel).first().boundingBox())!;
  return [b.x + b.width / 2, b.y + b.height / 2];
};
const isLit = ([r, g]: number[]) => r > 92 && g < 120;
const isOff = ([r]: number[]) => r < 80;

for (const theme of ['light', 'dark'] as const) {
  test(`7-segment digit lights exactly the powered segments (${theme})`, async ({ page }) => {
    await open(page, theme);
    const id = await place(page, 'seven-segment');
    for (const k of [1, 3]) {
      await frame(page, id, k);
      for (const [glyph, on] of Object.entries(DIGITS)) {
        await show(page, id, Object.fromEntries(SEGS.map((s) => [`seg_${s}`, on.includes(s) ? 0.55 : 0])));
        await page.waitForTimeout(80);
        for (const s of SEGS) {
          const [x, y] = await centre(page, `[data-part="${id}"] [data-seg="${s}"]`);
          const px = await rgbAt(page, x, y);
          const tag = `digit ${glyph} segment ${s} zoom ${k} ${theme} rgb ${px.map(Math.round)}`;
          if (on.includes(s)) expect(isLit(px), tag).toBe(true);
          else expect(isOff(px), tag).toBe(true);
        }
      }
    }
  });

  test(`7-segment screenshots at zoom 3 (${theme})`, async ({ page }) => {
    await open(page, theme);
    const id = await place(page, 'seven-segment');
    for (const [glyph, on] of Object.entries(DIGITS)) {
      const box = await frame(page, id, 3);
      await show(page, id, Object.fromEntries(SEGS.map((s) => [`seg_${s}`, on.includes(s) ? 0.55 : 0])));
      await page.waitForTimeout(120);
      const clip = { x: Math.max(0, box.x - 30), y: Math.max(0, box.y - 20), width: box.width + 60, height: box.height + 40 };
      await page.screenshot({ path: `shots/seven-segment-${glyph.replace('.', 'dp')}-${theme}.png`, clip });
    }
  });

  test(`4-digit display shows multiplexed duty on the right digits (${theme})`, async ({ page }) => {
    await open(page, theme);
    const id = await place(page, 'seven-segment-4digit');
    // Digit n shows glyph n at the averaged duty of a 1-in-4 multiplex (9 mA peak / 20 mA / 4).
    const glyphs = ['7', '8', '0', '2.'];
    const outs: Record<string, number> = {};
    glyphs.forEach((g, i) => SEGS.forEach((s) => (outs[`d${i + 1}_${s}`] = DIGITS[g].includes(s) ? 0.11 : 0)));
    for (const k of [1, 3]) {
      const box = await frame(page, id, k);
      await show(page, id, outs);
      await page.waitForTimeout(120);
      const polys = page.locator(`[data-part="${id}"] [data-seg]`);
      expect(await polys.count()).toBe(32);
      for (let i = 0; i < 32; i++) {
        const el = polys.nth(i);
        const b = (await el.boundingBox())!;
        const d = Math.floor(i / 8);
        const s = DOM_ORDER[i % 8]; // the digit draws its bars in this order, then the point
        const px = await rgbAt(page, b.x + b.width / 2, b.y + b.height / 2);
        const on = DIGITS[glyphs[d]].includes(s);
        const tag = `4-digit d${d + 1} ${s} zoom ${k} ${theme} rgb ${px.map(Math.round)}`;
        if (on) expect(isLit(px), tag).toBe(true);
        else expect(isOff(px), tag).toBe(true);
      }
      if (k === 3) await page.screenshot({ path: `shots/seven-segment-4digit-${theme}.png`, clip: { x: Math.max(0, box.x - 30), y: Math.max(0, box.y - 20), width: box.width + 60, height: box.height + 40 } });
    }
  });
}
