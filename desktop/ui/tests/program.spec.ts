import { expect, test, type Page } from '@playwright/test';

const BASE = process.env.PB_BASE ?? `http://localhost:${process.env.PB_PORT ?? '4173'}`;

async function open(page: Page, theme: 'light' | 'dark', enabled: boolean | null) {
  await page.addInitScript(
    ([t, e]) => {
      localStorage.setItem('pinboard.theme', t as string);
      (window as unknown as { __pinboardMock: unknown }).__pinboardMock = { program_mode_enabled: e };
    },
    [theme, enabled],
  );
  await page.goto(BASE);
  await page.getByTestId('board-uno').click();
  await page.getByTestId('shell').waitFor();
  await page.getByRole('tab', { name: 'Program' }).click();
  await page.getByTestId('program-mode').waitFor();
  await page.waitForTimeout(500);
}

test('first visit dialog', async ({ page }) => {
  await open(page, 'dark', null);
  await page.getByTestId('enable-dialog').waitFor();
  await page.screenshot({ path: 'shots/program-first-visit.png' });
  await page.getByTestId('keep-disabled').click();
  await page.getByTestId('shell').waitFor();
  await page.getByRole('tab', { name: 'Build' }).waitFor();
});

for (const theme of ['light', 'dark'] as const) {
  test(`editor ${theme}`, async ({ page }) => {
    await open(page, theme, true);
    await page.locator('.view-line').first().waitFor();
    await page.waitForTimeout(700);
    await page.screenshot({ path: `shots/program-editor-${theme}.png` });
  });
}

test('serial monitor, plotter, output', async ({ page }) => {
  await open(page, 'dark', true);
  await page.locator('.view-line').first().waitFor();
  await page.getByTestId('verify').click();
  await page.getByTestId('setup-help').waitFor();
  await page.screenshot({ path: 'shots/program-output-setup.png' });
  await page.getByRole('tab', { name: 'Serial Monitor' }).click();
  await page.waitForTimeout(200);
  await page.screenshot({ path: 'shots/program-monitor-disconnected.png' });
  await page.evaluate(() => {
    (window as unknown as { __pbConnect: (c: boolean) => void }).__pbConnect(true);
    const f = (window as unknown as { __pbSerial: (s: string) => void }).__pbSerial;
    for (let i = 0; i < 4; i++) f(`LED ${i % 2 ? "off" : "on"}\r\n`);
    for (let i = 0; i < 160; i++) f(`sine:${(Math.sin(i / 8) * 100).toFixed(1)},cos:${(Math.cos(i / 8) * 100).toFixed(1)},ramp:${i % 60}\r\n`);
  });
  await page.screenshot({ path: 'shots/program-monitor.png' });
  await page.getByRole('tab', { name: 'Serial Plotter' }).click();
  await page.waitForTimeout(500);
  await page.getByTestId('plot-pause').click();
  await expect(page.getByTestId('plot-pause')).toHaveText('Resume');
  await page.screenshot({ path: 'shots/program-plotter.png' });
});

test('disabled greyed', async ({ page }) => {
  await open(page, 'light', false);
  await page.getByTestId('enable-banner').waitFor();
  await page.locator('.view-line').first().waitFor();
  await page.waitForTimeout(400);
  await page.screenshot({ path: 'shots/program-disabled.png' });
});

test('edit survives switching to Build and back', async ({ page }) => {
  await open(page, 'dark', true);
  await page.locator('.view-line').first().waitFor();
  await page.locator('.monaco-editor').first().click();
  await page.keyboard.press('Control+End');
  await page.keyboard.press('Meta+End');
  await page.keyboard.type('// keep-me-42');
  await page.getByRole('tab', { name: 'Build' }).click();
  await page.getByTestId('program-mode').waitFor({ state: 'detached' });
  await page.getByRole('tab', { name: 'Program' }).click();
  await page.getByTestId('program-mode').waitFor();
  await page.locator('.view-line').first().waitFor();
  await expect(page.locator('.monaco-editor .view-lines')).toContainText('keep-me-42');
});

test('board picker and status line use the display names', async ({ page }) => {
  await open(page, 'light', true);
  await page.locator('.view-line').first().waitFor();
  await expect(page.getByRole('combobox', { name: 'Board' })).toContainText('Uno R3');
  await expect(page.locator('footer.status')).toContainText('Uno R3');
  await expect(page.locator('footer.status')).not.toContainText('Arduino Uno');
});
