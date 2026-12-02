import { test } from '@playwright/test';

const BASE = process.env.PB_BASE ?? `http://localhost:${process.env.PB_PORT ?? '4173'}`;

for (const theme of ['light', 'dark'] as const) {
  test(`screenshots ${theme}`, async ({ page }) => {
    await page.addInitScript((t) => localStorage.setItem('pinboard.theme', t), theme);
    await page.goto(BASE);
    await page.getByTestId('start-screen').waitFor();
    await page.waitForTimeout(600);
    await page.screenshot({ path: `shots/start-${theme}.png` });

    await page.getByTestId('board-uno').click();
    await page.getByTestId('shell').waitFor();
    await page.waitForTimeout(600);
    await page.screenshot({ path: `shots/shell-${theme}.png` });

    await page.getByTestId('menu-button').click();
    await page.getByText('Templates').first().hover();
    await page.waitForTimeout(400);
    await page.screenshot({ path: `shots/menu-${theme}.png` });
  });
}
