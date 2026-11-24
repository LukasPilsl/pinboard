import { expect, test, type Page } from '@playwright/test';

const BASE = 'http://localhost:4173';

async function open(page: Page, mock: Record<string, unknown>) {
  await page.addInitScript((m) => {
    localStorage.setItem('pinboard.theme', 'dark');
    (window as unknown as { __serialMock: unknown }).__serialMock = m;
  }, mock);
  await page.goto(BASE);
  await page.getByTestId('board-uno').click();
  await page.getByTestId('shell').waitFor();
  await page.getByTestId('serial-chip').click();
  await page.getByTestId('serial-panel').waitFor();
}

test('not installed, then install', async ({ page }) => {
  await open(page, { state: 'not_installed' });
  await page.screenshot({ path: 'shots/serial-not-installed.png' });
  await page.getByTestId('serial-install').click();
  await page.getByTestId('serial-wrote').waitFor();
  await expect(page.getByTestId('serial-port')).toHaveText('/dev/ttys004');
  await page.screenshot({ path: 'shots/serial-exposed.png' });
});

test('blocked by Program mode', async ({ page }) => {
  await open(page, { state: 'blocked', installed: true });
  await expect(page.getByTestId('serial-blocked')).toContainText('port not exposed');
  await page.screenshot({ path: 'shots/serial-blocked.png' });
});
