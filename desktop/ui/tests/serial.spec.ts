import { expect, test, type Page } from '@playwright/test';

const BASE = process.env.PB_BASE ?? `http://localhost:${process.env.PB_PORT ?? '4173'}`;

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
  await open(page, { state: 'not_installed', message: 'The Arduino IDE connection is not installed yet.' });
  await page.screenshot({ path: 'shots/serial-not-installed.png' });
  await page.getByTestId('serial-install').click();
  await page.getByTestId('serial-wrote').waitFor();
  await expect(page.getByTestId('serial-message')).toContainText('Restart the Arduino IDE once');
  await expect(page.getByTestId('serial-port')).toHaveText('/dev/ttys004');
  await page.screenshot({ path: 'shots/serial-exposed.png' });
});

test('install from before the monitor helper offers Update', async ({ page }) => {
  await open(page, { state: 'needs_update', installed: false, message: 'Update the Arduino IDE connection: click Install again, then restart the Arduino IDE' });
  await expect(page.getByTestId('serial-message')).toContainText('click Install again');
  await expect(page.getByTestId('serial-install')).toHaveCount(0);
  await page.screenshot({ path: 'shots/serial-needs-update.png' });
  await page.getByTestId('serial-update').click();
  await expect(page.getByTestId('serial-message')).toContainText('Restart the Arduino IDE once');
});

test('blocked by Program mode', async ({ page }) => {
  await open(page, { state: 'blocked', installed: true, message: 'Program mode is on for this project, so the port is hidden from the Arduino IDE.' });
  await expect(page.getByTestId('serial-message')).toContainText('Program mode is on');
  await page.screenshot({ path: 'shots/serial-message.png' });
});
