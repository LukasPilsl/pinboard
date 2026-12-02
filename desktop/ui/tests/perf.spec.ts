import { test } from '@playwright/test';

// Frame-time probe, opt-in: PERF=1 npx playwright test perf. Pans and wheel-zooms at fixed zooms, records rAF intervals.
const BASE = process.env.PB_BASE ?? process.env.BASE ?? `http://localhost:${process.env.PB_PORT ?? '4173'}`;
const q = (a: number[], p: number) => [...a].sort((x, y) => x - y)[Math.min(a.length - 1, Math.floor(a.length * p))];

for (const board of ['uno', 'mega2560']) {
  test(`perf ${board}`, async ({ page }) => {
    test.skip(!process.env.PERF, 'opt-in');
    test.setTimeout(240_000);
    await page.addInitScript(() => localStorage.setItem('pinboard.theme', 'light'));
    await page.goto(BASE);
    await page.getByTestId(`board-${board}`).click();
    await page.getByTestId('board-art').waitFor();
    await page.waitForFunction(() => (window as any).__pinboard?.ready);
    await page.waitForTimeout(500);
    const c = page.getByTestId('canvas');
    const box = (await c.boundingBox())!;
    const cx = box.x + box.width / 2;
    const cy = box.y + box.height / 2;
    const out: string[] = [];
    const goto = async (target: number) => {
      await page.evaluate(() => window.dispatchEvent(new Event('pinboard:fit')));
      await page.waitForTimeout(300);
      const k0 = Number(await c.getAttribute('data-zoom'));
      await page.mouse.move(cx, cy);
      for (let i = 0; i < 80 && Math.abs(Math.log(Number(await c.getAttribute('data-zoom')) / (k0 * target))) > 0.05; i++) {
        await page.mouse.wheel(0, -200);
        await page.waitForTimeout(20);
      }
    };
    for (const target of [1, 3, 9]) {
      for (const mode of ['pan', 'zoom']) {
        await goto(target);
        await page.evaluate(() => {
          const w = window as any;
          w.__ft = [];
          w.__stop = false;
          let last = performance.now();
          const f = (t: number) => {
            w.__ft.push(t - last);
            last = t;
            if (!w.__stop) requestAnimationFrame(f);
          };
          requestAnimationFrame(f);
        });
        if (mode === 'pan') {
          await page.mouse.move(box.x + 10, box.y + 10);
          await page.mouse.down();
          for (let i = 0; i < 90; i++) await page.mouse.move(box.x + 10 + 60 + Math.sin(i / 8) * 50, box.y + 10 + 60 + Math.cos(i / 8) * 40);
          await page.mouse.up();
        } else {
          await page.mouse.move(cx, cy);
          for (let i = 0; i < 40; i++) await page.mouse.wheel(0, i % 2 ? 60 : -60);
        }
        await page.waitForTimeout(100);
        const ft: number[] = await page.evaluate(() => {
          (window as any).__stop = true;
          return (window as any).__ft.slice(2);
        });
        out.push(`${board} ${target * 100}% ${mode}: n=${ft.length} p50=${q(ft, 0.5).toFixed(1)}ms p95=${q(ft, 0.95).toFixed(1)}ms max=${Math.max(...ft).toFixed(0)}`);
      }
    }
    console.log('\n' + out.join('\n'));
  });
}
