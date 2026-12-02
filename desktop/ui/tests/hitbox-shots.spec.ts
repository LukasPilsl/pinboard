import { test } from '@playwright/test';
import { mkdirSync } from 'node:fs';

// Screenshots at zoom 3 of every component with its hit box (red) and pin hover radius (blue) outlined.
// HB_OUT picks the folder (e.g. before/after); uses only store APIs so it also runs on older builds.
const BASE = process.env.PB_BASE ?? `http://localhost:${process.env.PB_PORT ?? '4173'}`;
const OUT = process.env.HB_OUT ?? 'shots/hitboxes';

test('hitbox outlines at zoom 3', async ({ page }) => {
  mkdirSync(OUT, { recursive: true });
  await page.addInitScript(() => localStorage.setItem('pinboard.theme', 'light'));
  await page.goto(BASE);
  await page.getByTestId('board-uno').click();
  await page.getByTestId('board-art').waitFor();
  await page.waitForFunction(() => (window as any).__pinboard?.ready);
  await page.waitForTimeout(300);
  await page.getByTestId('menu-button').click();
  await page.getByText('Templates').first().hover();
  await page.getByTestId('menu-template-blink_classic').click();
  await page.waitForFunction(() => (window as any).__pinboard.parts.length === 2);
  await page.evaluate(() => {
    const s = (window as any).__pinboard;
    s.parts = [];
    s.wires = [];
  });
  for (const name of ['jumper', 'led', 'potentiometer', 'pushbutton', 'resistor']) {
    const id = await page.evaluate(async (n) => {
      const s = (window as any).__pinboard;
      s.parts = [];
      for (const a of ['e30', 'f30', 'd30']) {
        const p = await s.addPart(n, 0, a, 0);
        if (p) return p.id as string;
      }
      return null;
    }, name);
    if (!id) continue;
    await page.evaluate(() => ((window as any).__pinboard.selection = null));
    await page.getByRole('button', { name: 'Fit to view' }).click();
    const canvas = page.getByTestId('canvas');
    const cb = (await canvas.boundingBox())!;
    const g0 = await page.evaluate((p) => (window as any).__pinboard.geom((window as any).__pinboard.partById(p)).centre as [number, number], id);
    const scr = async (mm: [number, number]): Promise<[number, number]> => [
      cb.x + Number(await canvas.getAttribute('data-vx')) + mm[0] * Number(await canvas.getAttribute('data-zoom')),
      cb.y + Number(await canvas.getAttribute('data-vy')) + mm[1] * Number(await canvas.getAttribute('data-zoom')),
    ];
    const at = await scr(g0);
    await page.mouse.move(at[0], at[1]);
    for (let i = 0; i < 60; i++) {
      const k = Number(await canvas.getAttribute('data-zoom'));
      if (Math.abs(Math.log(k / 3)) < 0.04) break;
      await page.mouse.wheel(0, -Math.max(-400, Math.min(400, Math.log(3 / k) / 0.0018)));
      await page.waitForTimeout(30);
    }
    await page.mouse.move(cb.x + 5, cb.y + 5);
    await page.waitForTimeout(200);
    const k = Number(await canvas.getAttribute('data-zoom'));
    const g = await page.evaluate((p) => {
      const s = (window as any).__pinboard;
      const q = s.geom(s.partById(p));
      return { c: q.centre as [number, number], h: q.half as [number, number], pins: q.pins as { x: number; y: number }[] };
    }, id);
    const c = await scr(g.c);
    const pins = await Promise.all(g.pins.map((p) => scr([p.x, p.y])));
    await page.evaluate(
      ([cx, cy, hx, hy, pp, r]) => {
        const d = document.createElement('div');
        d.id = 'hb-overlay';
        d.style.cssText = 'position:fixed;inset:0;pointer-events:none;z-index:99999';
        const box = document.createElement('div');
        box.style.cssText = `position:absolute;left:${cx - hx}px;top:${cy - hy}px;width:${2 * hx}px;height:${2 * hy}px;border:1px solid #e5484d;box-sizing:border-box`;
        d.appendChild(box);
        for (const [x, y] of pp as [number, number][]) {
          const o = document.createElement('div');
          o.style.cssText = `position:absolute;left:${x - (r as number)}px;top:${y - (r as number)}px;width:${2 * (r as number)}px;height:${2 * (r as number)}px;border:1px solid #2f6fe0;border-radius:50%;box-sizing:border-box`;
          d.appendChild(o);
        }
        document.body.appendChild(d);
      },
      [c[0], c[1], g.h[0] * k, g.h[1] * k, pins, Math.max(1.27 * k, Number(process.env.HB_R ?? 10))] as const,
    );
    const pad = 30;
    const x0 = Math.max(cb.x, c[0] - g.h[0] * k - pad);
    const y0 = Math.max(cb.y, c[1] - g.h[1] * k - pad);
    await page.screenshot({
      path: `${OUT}/${name}.png`,
      clip: { x: x0, y: y0, width: Math.min(cb.x + cb.width - x0, 2 * g.h[0] * k + 2 * pad), height: Math.min(cb.y + cb.height - y0, 2 * g.h[1] * k + 2 * pad) },
    });
    await page.evaluate(() => document.getElementById('hb-overlay')?.remove());
  }
});
