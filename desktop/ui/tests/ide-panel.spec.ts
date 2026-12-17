import { expect, test, type Page } from '@playwright/test';

const BASE = process.env.PB_BASE ?? `http://localhost:${process.env.PB_PORT ?? '4173'}`;
const SHOTS = process.env.PB_SHOTS ?? 'shots';
const LONG = '/Users/someone/Documents/Arduino/projects/very-long-folder-name-for-the-sketchbook-location';

async function open(page: Page, theme: 'light' | 'dark', mock: Record<string, unknown> = {}) {
  await page.addInitScript(
    ([t, m]) => {
      localStorage.setItem('pinboard.theme', t as string);
      (window as unknown as { __serialMock: unknown }).__serialMock = m;
    },
    [theme, { state: 'not_installed', sketchbook: LONG, port: '/dev/ttys004', message: 'The Arduino IDE connection is not installed yet.', ...mock }],
  );
  await page.goto(BASE);
}

async function checkPanel(page: Page) {
  const panel = page.getByTestId('serial-panel');
  await panel.waitFor();
  const vp = page.viewportSize()!;
  const box = (await panel.boundingBox())!;
  expect(box.x).toBeGreaterThanOrEqual(0);
  expect(box.y).toBeGreaterThanOrEqual(0);
  expect(box.x + box.width).toBeLessThanOrEqual(vp.width);
  expect(box.y + box.height).toBeLessThanOrEqual(vp.height);
  // Never covers the zoom control.
  const zoom = (await page.getByTestId('zoom-level').boundingBox())!;
  const overlap = box.x < zoom.x + zoom.width && box.x + box.width > zoom.x && box.y < zoom.y + zoom.height && box.y + box.height > zoom.y;
  expect(overlap, 'panel overlaps the zoom control').toBe(false);
  // No text element is clipped horizontally.
  const clipped = await panel.evaluate((root) =>
    [root, ...root.querySelectorAll('*')]
      .filter((el) => (el as HTMLElement).scrollWidth > (el as HTMLElement).clientWidth + 1 && getComputedStyle(el).display !== 'inline' && (el.textContent ?? '').trim())
      .map((el) => `${el.tagName}.${(el as HTMLElement).className}: ${(el as HTMLElement).scrollWidth} > ${(el as HTMLElement).clientWidth}`),
  );
  expect(clipped).toEqual([]);
}

for (const theme of ['light', 'dark'] as const) {
  for (const width of [900, 1280, 1600]) {
    test(`IDE panel fits at ${width}px, ${theme}`, async ({ page }) => {
      await page.setViewportSize({ width, height: 800 });
      await open(page, theme);
      await page.getByTestId('board-uno').click();
      await page.getByTestId('shell').waitFor();
      await page.getByTestId('serial-chip').click();
      await checkPanel(page);
      if (theme === 'light' || width === 1280) await page.screenshot({ path: `${SHOTS}/ide-panel-${width}-${theme}.png` });
    });
  }
}

test('top bar button opens the same panel, hint shows once', async ({ page }) => {
  await open(page, 'light');
  await page.getByTestId('board-uno').click();
  await page.getByTestId('shell').waitFor();
  await expect(page.getByTestId('ide-hint')).toContainText('Use Arduino IDE 2.x with this board');
  await page.screenshot({ path: `${SHOTS}/topbar-ide-button.png`, clip: { x: 0, y: 0, width: 1280, height: 120 } });
  await page.getByTestId('ide-hint-connect').click();
  await expect(page.getByTestId('serial-panel')).toBeVisible();
  await expect(page.getByTestId('ide-hint')).toHaveCount(0);
  await page.keyboard.press('Escape');
  await expect(page.getByTestId('serial-panel')).toHaveCount(0);
  await expect(page.getByTestId('ide-button')).toBeFocused();
  await page.reload();
  await page.getByTestId('board-uno').click();
  await page.getByTestId('shell').waitFor();
  await expect(page.getByTestId('ide-hint')).toHaveCount(0);
  const btn = page.getByRole('button', { name: 'Arduino IDE connection' });
  await btn.focus();
  await page.keyboard.press('Enter');
  await expect(page.getByTestId('serial-panel')).toBeVisible();
});

test('hint can be dismissed; hidden on Windows, button still explains', async ({ page }) => {
  await open(page, 'light', { state: 'unsupported' });
  await page.getByTestId('board-uno').click();
  await page.getByTestId('shell').waitFor();
  await expect(page.getByTestId('ide-hint')).toHaveCount(0);
  await page.getByTestId('ide-button').click();
  await expect(page.getByTestId('serial-message')).toHaveText('Not available on Windows yet.');
});

test('hint dismiss button', async ({ page }) => {
  await open(page, 'light');
  await page.getByTestId('board-uno').click();
  await page.getByTestId('ide-hint-dismiss').click();
  await expect(page.getByTestId('ide-hint')).toHaveCount(0);
});

for (const theme of ['light', 'dark'] as const) {
  test(`start screen, ${theme}`, async ({ page }) => {
    await open(page, theme);
    await expect(page.getByTestId('board-uno')).toContainText('Uno R3');
    await expect(page.getByTestId('board-uno')).toContainText('Compatible with Arduino Uno (ATmega328P)');
    await expect(page.getByTestId('board-mega2560')).toContainText('Mega 2560 R3');
    await expect(page.getByTestId('board-facts-mega2560')).toContainText('54 digital');
    await expect(page.getByTestId('board-mega2560').locator('[data-testid="board-art"]')).toHaveCount(1);
    await page.screenshot({ path: `${SHOTS}/start-${theme}.png` });
    await page.getByTestId('board-uno').click();
    await expect(page.getByText('Uno R3', { exact: true })).toBeVisible();
  });
}
