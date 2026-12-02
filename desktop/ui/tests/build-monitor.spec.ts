import { expect, test } from '@playwright/test';

const BASE = process.env.PB_BASE ?? `http://localhost:${process.env.PB_PORT ?? '4173'}`;

test('Build mode serial monitor drawer shows output and offers a send box', async ({ page }) => {
  await page.addInitScript(() => localStorage.setItem('pinboard.theme', 'dark'));
  await page.goto(BASE);
  await page.getByTestId('board-uno').click();
  await page.getByTestId('shell').waitFor();
  await expect(page.getByTestId('build-serial-drawer')).toHaveCount(0);
  // Output that arrives while the drawer is closed is kept.
  await page.evaluate(() => (window as any).__pbSerial?.('early line\r\n'));
  await page.getByTestId('serial-monitor-toggle').click();
  await page.getByTestId('build-serial-drawer').waitFor();
  await expect(page.getByTestId('serial-monitor')).toBeVisible();
  await page.screenshot({ path: 'shots/build-monitor-disconnected.png' });
  await page.evaluate(() => {
    (window as any).__pbConnect(true);
    for (let i = 0; i < 5; i++) (window as any).__pbSerial(`Hello ${i}\r\n`);
  });
  await expect(page.getByTestId('serial-monitor')).toContainText('Hello 4');
  await expect(page.getByTestId('serial-monitor')).toContainText('early line');
  await expect(page.getByLabel('Message')).toBeVisible();
  await page.screenshot({ path: 'shots/build-monitor.png' });
  await page.getByRole('tab', { name: 'Serial Plotter' }).click();
  await page.getByLabel('Close serial drawer').click();
  await expect(page.getByTestId('build-serial-drawer')).toHaveCount(0);
});
