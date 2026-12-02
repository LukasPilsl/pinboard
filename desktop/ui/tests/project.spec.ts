import { expect, test, type Page } from '@playwright/test';

const BASE = process.env.PB_BASE ?? `http://localhost:${process.env.PB_PORT ?? '4173'}`;

async function start(page: Page, theme: 'light' | 'dark') {
  await page.addInitScript((t) => localStorage.setItem('pinboard.theme', t), theme);
  await page.goto(BASE);
  await page.getByTestId('start-screen').waitFor();
}

/** Saves the scratch project under /Users/demo/Pinboard/<name> through the dialog, then returns to start. */
async function saveAs(page: Page, name: string) {
  await page.getByTestId('menu-button').click();
  await page.getByTestId('menu-save').click();
  await page.getByTestId('save-dialog').waitFor();
  await page.getByTestId('browse').click();
  await page.getByTestId('project-name').fill(name);
  await page.getByTestId('save-submit').click();
  await page.getByTestId('save-dialog').waitFor({ state: 'detached' });
}

async function back(page: Page) {
  await page.getByTestId('menu-button').click();
  await page.getByTestId('menu-home').click();
}

for (const theme of ['light', 'dark'] as const) {
  test(`start screen with recents ${theme}`, async ({ page }) => {
    await start(page, theme);
    await page.getByTestId('board-uno').click();
    await page.getByTestId('shell').waitFor();
    await saveAs(page, 'Blinky');
    await back(page);
    await page.getByTestId('board-mega2560').click();
    await page.getByTestId('shell').waitFor();
    await saveAs(page, 'Weather_Station');
    await back(page);
    await page.getByTestId('board-uno').click();
    await page.getByTestId('shell').waitFor();
    await saveAs(page, 'Old_Demo');
    await back(page);
    await page.evaluate(() => (window as any).__pbFs.remove('/Users/demo/Pinboard/Old_Demo/Old_Demo.pinboard'));
    await page.getByTestId('board-uno').click();
    await page.getByTestId('shell').waitFor();
    await back(page);
    await page.getByTestId('recent-list').waitFor();
    await page.waitForTimeout(500);
    await page.screenshot({ path: `shots/project-start-${theme}.png` });
  });
}

test('menu with open recent flyout', async ({ page }) => {
  await start(page, 'light');
  await page.getByTestId('board-uno').click();
  await saveAs(page, 'Blinky');
  await back(page);
  await page.getByTestId('recent-Blinky').click();
  await page.getByTestId('shell').waitFor();
  await page.getByTestId('menu-button').click();
  await page.getByTestId('menu-recent').hover();
  await page.getByTestId('recent-flyout').waitFor();
  await page.waitForTimeout(300);
  await page.screenshot({ path: 'shots/project-menu-recent.png' });
});

test('save dialog: validation error, valid state, reopen from recent', async ({ page }) => {
  await start(page, 'light');
  await page.getByTestId('board-uno').click();
  await page.getByTestId('shell').waitFor();
  await expect(page).toHaveTitle('Untitled — Pinboard');
  await page.keyboard.press('ControlOrMeta+s');
  await page.getByTestId('save-dialog').waitFor();
  await page.getByTestId('project-name').fill('my project!');
  await page.getByTestId('browse').click();
  await page.waitForTimeout(250);
  await expect(page.getByTestId('name-error')).toContainText('letters, digits');
  await page.screenshot({ path: 'shots/project-save-error.png' });
  await page.getByTestId('project-name').fill('Blinky_1');
  await page.getByTestId('project-description').fill('Blinks the built-in LED');
  await expect(page.getByTestId('preview')).toContainText('/Users/demo/Pinboard/Blinky_1/Blinky_1.pinboard');
  await page.screenshot({ path: 'shots/project-save-valid.png' });
  await page.getByTestId('save-submit').click();
  await page.getByTestId('save-dialog').waitFor({ state: 'detached' });
  await expect(page).toHaveTitle('Blinky_1 — Pinboard');

  // A second project in the same place collides with the existing folder.
  await back(page);
  await page.getByTestId('board-uno').click();
  await page.keyboard.press('ControlOrMeta+s');
  await page.getByTestId('browse').click();
  await page.getByTestId('project-name').fill('Blinky_1');
  await page.getByTestId('save-submit').click();
  await expect(page.getByTestId('backend-error')).toContainText('already exists');
  await page.keyboard.press('Escape');

  // Reopen from recent.
  await back(page);
  await page.getByTestId('recent-Blinky_1').click();
  await expect(page).toHaveTitle('Blinky_1 — Pinboard');
});

test('dirty marker, leave guard and saved circuit reloads', async ({ page }) => {
  await start(page, 'light');
  await page.getByTestId('board-uno').click();
  await page.getByTestId('shell').waitFor();
  await saveAs(page, 'Dirty_Test');
  await expect(page).toHaveTitle('Dirty_Test — Pinboard');
  await page.evaluate(() => {
    const s = (window as any).__pinboard;
    s.checkpoint();
    s.bbs = [{ id: 1, preset: 'half', x: 20, y: 5, rot: 0 }];
  });
  await expect(page).toHaveTitle('• Dirty_Test — Pinboard');
  await page.keyboard.press('ControlOrMeta+s');
  await expect(page).toHaveTitle('Dirty_Test — Pinboard');
  await page.evaluate(() => {
    const s = (window as any).__pinboard;
    s.checkpoint();
    s.bbs = [];
  });
  await back(page);
  await page.getByTestId('confirm-dialog').waitFor();
  await page.getByTestId('discard').click();
  await page.getByTestId('start-screen').waitFor();
  await page.getByTestId('recent-Dirty_Test').click();
  await page.getByTestId('shell').waitFor();
  await expect.poll(() => page.evaluate(() => (window as any).__pinboard.bbs.length)).toBe(1);
});
