import { expect, test, type Page } from '@playwright/test';

const BASE = process.env.PB_BASE ?? `http://localhost:${process.env.PB_PORT ?? '4173'}`;

async function center(page: Page, testid: string) {
  const b = (await page.getByTestId(testid).first().boundingBox())!;
  return { x: b.x + b.width / 2, y: b.y + b.height / 2 };
}

const zoom = async (page: Page) => Number(await page.getByTestId('canvas').getAttribute('data-zoom'));

async function zoomTo(page: Page, at: { x: number; y: number }, target: number) {
  await page.mouse.move(at.x, at.y);
  for (let i = 0; i < 30 && Math.abs(Math.log((await zoom(page)) / target)) > 0.04; i++) {
    const f = Math.log(target / (await zoom(page)));
    await page.mouse.wheel(0, -Math.max(-400, Math.min(400, f / 0.0018)));
    await page.waitForTimeout(30);
  }
}

for (const board of ['uno', 'mega2560'] as const) {
  for (const theme of ['light', 'dark'] as const) {
    test(`board canvas ${board} ${theme}`, async ({ page }) => {
      await page.addInitScript((t) => localStorage.setItem('pinboard.theme', t), theme);
      await page.goto(BASE);
      await page.getByTestId(`board-${board}`).click();
      await page.getByTestId('board-art').waitFor();
      await page.waitForTimeout(500);
      const k0 = await zoom(page);
      await page.screenshot({ path: `shots/board-${board}-${theme}-fit.png` });

      // Zoom toward a header: stays crisp, silk text appears, pin tooltip works.
      const d13 = await center(page, 'pin-D13-' + (board === 'uno' ? 'IOH' : 'JP6'));
      await zoomTo(page, d13, k0 * 3);
      await page.waitForTimeout(150);
      await page.screenshot({ path: `shots/board-${board}-${theme}-z3.png` });

      const p = await center(page, 'pin-D13-' + (board === 'uno' ? 'IOH' : 'JP6'));
      await zoomTo(page, p, k0 * 9);
      const p2 = await center(page, 'pin-D13-' + (board === 'uno' ? 'IOH' : 'JP6'));
      await page.mouse.move(p2.x, p2.y);
      await page.getByTestId('pin-tip').waitFor();
      await expect(page.getByTestId('pin-tip')).toContainText('D13');
      await page.screenshot({ path: `shots/board-${board}-${theme}-z9.png` });

      // Fit returns to the initial view.
      await page.getByRole('button', { name: 'Fit to view' }).click();
      await page.waitForTimeout(100);
      expect(await zoom(page)).toBeCloseTo(k0, 2);

      // Label region at medium zoom (mounting holes vs section labels).
      await zoomTo(page, { x: 640, y: 450 }, k0 * 2);
      await page.screenshot({ path: `shots/board-${board}-${theme}-z2.png` });
    });
  }
}
