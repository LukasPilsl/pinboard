import { test } from '@playwright/test';
import { mkdirSync } from 'node:fs';

// Screenshots at zoom 3, device scale 4, of every TO-92 part (pin letters), light and dark.
const BASE = process.env.PB_BASE ?? `http://localhost:${process.env.PB_PORT ?? '4173'}`;
const OUT = process.env.HB_OUT ?? 'shots/to92';

test.use({ deviceScaleFactor: 4 });

for (const theme of ['light', 'dark'] as const) {
  test(`to92 pin letters ${theme}`, async ({ page }) => {
    mkdirSync(OUT, { recursive: true });
    await page.addInitScript((t) => localStorage.setItem('pinboard.theme', t), theme);
    await page.goto(BASE);
    await page.getByTestId('board-uno').click();
    await page.getByTestId('board-art').waitFor();
    await page.waitForFunction(() => (window as any).__pinboard?.ready);
    await page.getByTestId('menu-button').click();
    await page.getByText('Templates').first().hover();
    await page.getByTestId('menu-template-blink_classic').click();
    await page.waitForFunction(() => (window as any).__pinboard.parts.length === 2);
    for (const name of ['npn-2n2222', 'npn-bc547', 'pnp-2n3906', 'mosfet-n-2n7000']) {
      const id = await page.evaluate(async (n) => {
        const s = (window as any).__pinboard;
        s.parts = [];
        const ids = ['e30', 'f30', 'd30', ...s.layouts[s.bbs[0].preset].holes.map((h: any) => h.id)];
        for (const a of ids) {
          const p = await s.addPart(n, 0, a, 0);
          if (p) return p.id as string;
        }
        return null;
      }, name);
      if (!id) throw new Error('not placed ' + name);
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
      const c = await scr(g0);
      await page.screenshot({ path: `${OUT}/${name}-${theme}.png`, clip: { x: c[0] - 40, y: c[1] - 30, width: 80, height: 60 } });
    }
  });
}
