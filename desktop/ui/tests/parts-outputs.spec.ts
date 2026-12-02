import { expect, test, type Page } from '@playwright/test';

// rgb-led and led-bar art driven by a mock snapshot with `part_outputs`: the dome shows the additive
// mix of the three channels and every bar segment glows on its own. Colours are sampled from a real
// screenshot at zoom 1 and 3 (px per mm), light and dark.
const BASE = process.env.PB_BASE ?? `http://localhost:${process.env.PB_PORT ?? '4173'}`;
const ANCHORS = ['e30', 'f30', 'd30', 'g30', 'c30', 'h30', 'b30', 'i30'];
const DPR = 2;

async function open(page: Page, theme: 'light' | 'dark') {
  await page.addInitScript((t) => {
    localStorage.setItem('pinboard.theme', t);
    (window as unknown as { __pinboardMock: unknown }).__pinboardMock = { program_mode_enabled: true };
  }, theme);
  await page.goto(BASE);
  await page.getByTestId('board-uno').click();
  await page.getByTestId('board-art').waitFor();
  await page.waitForFunction(() => (window as any).__pinboard?.ready && (window as any).__pinboard.boardPins.length > 0);
  await page.waitForTimeout(300);
  // The blink template brings the breadboard; then the parts are cleared.
  await page.getByTestId('menu-button').click();
  await page.getByText('Templates').first().hover();
  await page.getByTestId('menu-template-blink_classic').click();
  await page.waitForFunction(() => (window as any).__pinboard.parts.length === 2);
  await page.evaluate(() => {
    const s = (window as any).__pinboard;
    s.parts = [];
    s.wires = [];
  });
}

async function place(page: Page, name: string, anchors = ANCHORS) {
  const id = await page.evaluate(
    async ([n, as]) => {
      const s = (window as any).__pinboard;
      for (const a of as as string[]) {
        const p = await s.addPart(n, 0, a, 0);
        if (p) return p.id as string;
      }
      return null;
    },
    [name, anchors] as const,
  );
  expect(id, `${name} placed`).toBeTruthy();
  return id!;
}

/** Make the mock engine report these part outputs in every snapshot. */
async function report(page: Page, outputs: Record<string, Record<string, number>>) {
  await page.evaluate((o) => ((window as any).__mockSim.partOutputs = o), outputs);
  await page.waitForTimeout(120);
}

async function zoomTo(page: Page, sel: string, target: number) {
  await page.getByRole('button', { name: 'Fit to view' }).click();
  await page.waitForTimeout(150);
  const at = await centre(page, sel);
  const zoom = async () => Number(await page.getByTestId('canvas').getAttribute('data-zoom'));
  await page.mouse.move(at.x, at.y);
  for (let i = 0; i < 60 && Math.abs(Math.log((await zoom()) / target)) > 0.04; i++) {
    const f = Math.log(target / (await zoom()));
    await page.mouse.wheel(0, -Math.max(-400, Math.min(400, f / 0.0018)));
    await page.waitForTimeout(30);
  }
}

const centre = async (page: Page, sel: string) => {
  const b = (await page.locator(sel).first().boundingBox())!;
  return { x: b.x + b.width / 2, y: b.y + b.height / 2, b };
};

/** Colour (r,g,b) at CSS pixel (x, y) of a fresh screenshot. */
async function pixels(page: Page, pts: { x: number; y: number }[]) {
  await page.mouse.move(2, 2);
  await page.waitForTimeout(100);
  const png = (await page.screenshot()).toString('base64');
  return page.evaluate(
    async ([data, ps, dpr]) => {
      const img = new Image();
      img.src = `data:image/png;base64,${data}`;
      await img.decode();
      const c = document.createElement('canvas');
      c.width = img.width;
      c.height = img.height;
      const g = c.getContext('2d')!;
      g.drawImage(img, 0, 0);
      return (ps as { x: number; y: number }[]).map((p) => Array.from(g.getImageData(Math.round(p.x * (dpr as number)), Math.round(p.y * (dpr as number)), 1, 1).data.slice(0, 3)));
    },
    [png, pts, DPR] as const,
  );
}

for (const theme of ['light', 'dark'] as const) {
  for (const zoom of [1, 3]) {
    test(`rgb-led shows the additive mix ${theme} zoom ${zoom}`, async ({ page }) => {
      await open(page, theme);
      const id = await place(page, 'rgb-led');
      const dome = `[data-part="${id}"] [data-testid="rgb-dome"]`;
      await zoomTo(page, dome, zoom);
      const cases: [string, [number, number, number], string, (c: number[]) => boolean][] = [
        ['red', [1, 0, 0], 'rgb(255,0,0)', ([r, g, b]) => r > 150 && g < 110 && b < 110],
        ['green', [0, 1, 0], 'rgb(0,255,0)', ([r, g, b]) => g > 200 && r < 110 && b < 150],
        ['blue', [0, 0, 1], 'rgb(0,0,255)', ([r, g, b]) => b > 200 && r < 110 && g < 150],
        ['yellow', [1, 1, 0], 'rgb(255,255,0)', ([r, g, b]) => r > 200 && g > 200 && b < 110],
        // 5 V through 220 ohm: red 0.68, green 0.45: orange (the green channel is clearly weaker).
        ['orange', [0.68, 0.45, 0], 'rgb(255,169,0)', ([r, g, b]) => r > 200 && g > 90 && g < r - 40 && b < 110],
        ['cyan', [0, 1, 1], 'rgb(0,255,255)', ([r, g, b]) => g > 180 && b > 180 && r < 120],
        ['magenta', [1, 0, 1], 'rgb(255,0,255)', ([r, g, b]) => r > 180 && b > 180 && g < 130],
        ['pinkish white', [0.68, 0.45, 0.45], 'rgb(255,169,169)', ([r, g, b]) => r > 220 && g > 110 && b > 110 && Math.abs(g - b) < 25],
      ];
      for (const [name, [r, g, b], mix, ok] of cases) {
        await report(page, { [id]: { brightness_r: r, brightness_g: g, brightness_b: b, brightness: Math.max(r, g, b) } });
        await expect(page.locator(dome)).toHaveAttribute('data-mix', mix);
        const c = await centre(page, dome);
        const k = Number(await page.getByTestId('canvas').getAttribute('data-zoom'));
        const px = (await pixels(page, [{ x: c.x + 1.0 * k, y: c.y + 1.3 * k }]))[0];
        expect(ok(px), `${name} at zoom ${zoom} sampled rgb(${px})`).toBe(true);
        if (name === 'orange' || name === 'cyan') await page.screenshot({ path: `shots/parts-rgb-${name}-${theme}-z${zoom}.png`, clip: { x: c.b.x - 40, y: c.b.y - 40, width: c.b.width + 80, height: c.b.height + 80 } });
      }
      // All channels off: no hue (clear dome).
      await report(page, { [id]: { brightness_r: 0, brightness_g: 0, brightness_b: 0, brightness: 0 } });
      const c = await centre(page, dome);
      const k = Number(await page.getByTestId('canvas').getAttribute('data-zoom'));
      const [r, g, b] = (await pixels(page, [{ x: c.x + 1.0 * k, y: c.y + 1.3 * k }]))[0];
      expect(Math.max(r, g, b) - Math.min(r, g, b), `off dome rgb(${r},${g},${b}) has no hue`).toBeLessThan(40);
    });

    test(`led-bar glows per segment ${theme} zoom ${zoom}`, async ({ page }) => {
      await open(page, theme);
      const id = await place(page, 'led-bar');
      const seg = (n: number) => `[data-part="${id}"] [data-testid="bar-seg"][data-seg="${n}"]`;
      await zoomTo(page, seg(5), zoom);
      const lit = [1, 2, 5, 10];
      const o: Record<string, number> = { brightness: 0.63 };
      for (let n = 1; n <= 10; n++) o[`brightness_${n}`] = lit.includes(n) ? 0.63 : 0;
      await report(page, { [id]: o });
      const pts = await Promise.all(Array.from({ length: 10 }, (_, i) => centre(page, seg(i + 1))));
      const px = await pixels(page, pts);
      px.forEach(([r, g, b], i) => {
        const n = i + 1;
        if (lit.includes(n)) expect(g > 150 && g > r + 40 && g > b + 20, `segment ${n} lit at zoom ${zoom}: rgb(${r},${g},${b})`).toBe(true);
        else expect(Math.max(r, g, b) < 90, `segment ${n} dark at zoom ${zoom}: rgb(${r},${g},${b})`).toBe(true);
      });
      const box = (await page.locator(`[data-part="${id}"] [data-testid="part-art"]`).boundingBox())!;
      await page.screenshot({ path: `shots/parts-led-bar-${theme}-z${zoom}.png`, clip: { x: box.x - 30, y: box.y - 30, width: box.width + 60, height: box.height + 60 } });
    });
  }
}
