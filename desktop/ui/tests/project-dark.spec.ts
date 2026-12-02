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

test('menu with open recent flyout (dark)', async ({ page }) => {
  await start(page, 'dark');
  await page.getByTestId('board-uno').click();
  await saveAs(page, 'Blinky');
  await back(page);
  await page.getByTestId('recent-Blinky').click();
  await page.getByTestId('shell').waitFor();
  await page.getByTestId('menu-button').click();
  await page.getByTestId('menu-recent').hover();
  await page.getByTestId('recent-flyout').waitFor();
  await page.waitForTimeout(300);
  await page.screenshot({ path: 'shots/project-menu-recent-dark.png' });
});

test('save dialog dark: validation error, valid state, reopen from recent', async ({ page }) => {
  await start(page, 'dark');
  await page.getByTestId('board-uno').click();
  await page.getByTestId('shell').waitFor();
  await expect(page).toHaveTitle('Untitled — Pinboard');
  await page.keyboard.press('ControlOrMeta+s');
  await page.getByTestId('save-dialog').waitFor();
  await page.getByTestId('project-name').fill('my project!');
  await page.getByTestId('browse').click();
  await page.waitForTimeout(250);
  await expect(page.getByTestId('name-error')).toContainText('letters, digits');
  await page.screenshot({ path: 'shots/project-save-error-dark.png' });
  await page.getByTestId('project-name').fill('Blinky_1');
  await page.getByTestId('project-description').fill('Blinks the built-in LED');
  await expect(page.getByTestId('preview')).toContainText('/Users/demo/Pinboard/Blinky_1/Blinky_1.pinboard');
  await page.screenshot({ path: 'shots/project-save-valid-dark.png' });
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

