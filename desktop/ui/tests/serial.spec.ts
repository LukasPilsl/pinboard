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

test.describe('identify as an Arduino toggle', () => {
  const sw = (page: Page) => page.getByTestId('serial-identify');

  test('default off, real mouse and keyboard, persisted across reload', async ({ page }) => {
    await open(page, { state: 'exposed', installed: true, port: '/dev/ttys004', message: 'Restart the Arduino IDE once' });
    await expect(sw(page)).toHaveAttribute('role', 'switch');
    await expect(sw(page)).toHaveAttribute('aria-checked', 'false');
    await expect(sw(page)).toContainText('Identify as an Arduino Uno/Mega');
    await expect(sw(page)).toContainText('auto-select the board');
    await expect(page.getByTestId('serial-identify-note')).toContainText("Uses Arduino's USB identifiers for compatibility only; Pinboard is not affiliated with Arduino.");
    await expect(page.getByTestId('serial-identify-restart')).toHaveCount(0);
    await expect(page.getByTestId('serial-next')).toContainText('under Tools > Board once');
    await page.screenshot({ path: 'shots/serial-identify-off.png' });

    // Real mouse click.
    const box = (await sw(page).boundingBox())!;
    await page.mouse.click(box.x + 20, box.y + 10);
    await expect(sw(page)).toHaveAttribute('aria-checked', 'true');
    await expect(page.getByTestId('serial-identify-restart')).toContainText('Restart the Arduino IDE');
    await expect(page.getByTestId('serial-next')).toContainText('as Arduino Uno');
    await page.screenshot({ path: 'shots/serial-identify-on.png' });

    // Persisted: reload keeps it on.
    await page.reload();
    await page.getByTestId('board-uno').click();
    await page.getByTestId('shell').waitFor();
    await page.getByTestId('serial-chip').click();
    await expect(sw(page)).toHaveAttribute('aria-checked', 'true');

    // Real keyboard: Space and Enter toggle, and the focus ring shows.
    await sw(page).focus();
    await page.keyboard.press('Space');
    await expect(sw(page)).toHaveAttribute('aria-checked', 'false');
    await page.keyboard.press('Enter');
    await expect(sw(page)).toHaveAttribute('aria-checked', 'true');
    await page.keyboard.press('Space');
    await expect(sw(page)).toHaveAttribute('aria-checked', 'false');
    const ring = await sw(page).evaluate((el) => getComputedStyle(el).outlineStyle);
    expect(ring).not.toBe('none');
  });

  test('accessible name and description', async ({ page }) => {
    await open(page, { state: 'installed', installed: true, message: 'x' });
    await expect(page.getByRole('switch', { name: /Identify as an Arduino Uno\/Mega/ })).toBeVisible();
    await expect(sw(page)).toHaveAttribute('aria-describedby', 'identify-note');
  });
});
