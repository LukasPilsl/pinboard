import { expect, test, type Page } from '@playwright/test';
import { mkdirSync } from 'node:fs';

// K2 power parts: battery art per variant, the bench supply dial (drag-linear on input `voltage`), and
// screenshots at zoom 3 in both themes (PW_SHOTS picks the folder; default shots/power).
const BASE = process.env.PB_BASE ?? `http://localhost:${process.env.PB_PORT ?? '4173'}`;
const OUT = process.env.PW_SHOTS ?? 'shots/power';
const PARTS = ['battery-9v', 'battery-2xaa', 'battery-4xaa', 'battery-coin-cr2032', 'power-supply'];

async function open(page: Page, theme: 'light' | 'dark') {
  await page.addInitScript((t) => localStorage.setItem('pinboard.theme', t), theme);
  await page.goto(BASE);
  await page.getByTestId('board-uno').click();
  await page.getByTestId('board-art').waitFor();
  await page.waitForFunction(() => (window as any).__pinboard?.ready);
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

async function placeAtZoom3(page: Page, name: string): Promise<string> {
  const id = await page.evaluate(async (n) => {
    const s = (window as any).__pinboard;
    s.parts = [];
    for (const a of ['e30', 'f30', 'd30', 'g30']) {
      const p = await s.addPart(n, 0, a, 0);
      if (p) return p.id as string;
    }
    return null;
  }, name);
  expect(id, `${name} places`).toBeTruthy();
  await page.evaluate(() => ((window as any).__pinboard.selection = null));
  await page.getByRole('button', { name: 'Fit to view' }).click();
  const canvas = page.getByTestId('canvas');
  const cb = (await canvas.boundingBox())!;
  const num = async (a: string) => Number(await canvas.getAttribute(a));
  const centre = await page.evaluate((p) => (window as any).__pinboard.geom((window as any).__pinboard.partById(p)).centre as [number, number], id!);
  await page.mouse.move(cb.x + (await num('data-vx')) + centre[0] * (await num('data-zoom')), cb.y + (await num('data-vy')) + centre[1] * (await num('data-zoom')));
  for (let i = 0; i < 60; i++) {
    const k = await num('data-zoom');
    if (Math.abs(Math.log(k / 3)) < 0.04) break;
    await page.mouse.wheel(0, -Math.max(-400, Math.min(400, Math.log(3 / k) / 0.0018)));
    await page.waitForTimeout(30);
  }
  await page.mouse.move(cb.x + 5, cb.y + 5);
  await page.waitForTimeout(200);
  return id!;
}

for (const theme of ['light', 'dark'] as const) {
  test(`power parts at zoom 3 (${theme})`, async ({ page }) => {
    mkdirSync(OUT, { recursive: true });
    await open(page, theme);
    for (const name of PARTS) {
      const id = await placeAtZoom3(page, name);
      const g = await page.evaluate((p) => {
        const s = (window as any).__pinboard;
        const q = s.geom(s.partById(p));
        return { c: q.centre as [number, number], h: q.half as [number, number] };
      }, id);
      const canvas = page.getByTestId('canvas');
      const cb = (await canvas.boundingBox())!;
      const k = Number(await canvas.getAttribute('data-zoom'));
      const x = cb.x + Number(await canvas.getAttribute('data-vx')) + g.c[0] * k;
      const y = cb.y + Number(await canvas.getAttribute('data-vy')) + g.c[1] * k;
      const pad = 24;
      await page.screenshot({
        path: `${OUT}/${name}-${theme}.png`,
        clip: { x: Math.max(0, x - g.h[0] * k - pad), y: Math.max(0, y - g.h[1] * k - pad), width: 2 * g.h[0] * k + 2 * pad, height: 2 * g.h[1] * k + 2 * pad },
      });
    }
  });
}

test('power supply dial drags and updates the readout', async ({ page }) => {
  await open(page, 'light');
  const id = await placeAtZoom3(page, 'power-supply');
  const knob = page.locator(`[data-testid="psu-knob"]`).first();
  await expect(knob).toHaveAttribute('data-voltage', '5.00');
  const box = (await knob.boundingBox())!;
  const x = box.x + box.width / 2;
  const y = box.y + box.height / 2 + 4;
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x + 60, y, { steps: 6 });
  await page.mouse.up();
  const v = Number(await knob.getAttribute('data-voltage'));
  expect(v).toBeGreaterThan(5.5);
  expect(v).toBeLessThanOrEqual(12);
  await expect(page.getByTestId('psu-readout').first()).toHaveText(v.toFixed(2));
  expect(id).toBeTruthy();
});

test('battery variants render distinct art', async ({ page }) => {
  await open(page, 'light');
  const sizes: Record<string, number> = {};
  for (const name of PARTS.slice(0, 4)) {
    await placeAtZoom3(page, name);
    const n = await page.locator('[data-testid="battery-volts"]').count();
    expect(n, name).toBe(1);
    sizes[name] = await page.locator('[data-testid="canvas"] svg text').count();
  }
  expect(new Set(Object.values(sizes)).size).toBeGreaterThan(1);
});
