import { expect, test, type Page } from '@playwright/test';

// Modal dialogs (aria-modal) trap keyboard focus: Tab and Shift+Tab cycle inside, focus returns to the opener on close.
const BASE = process.env.PB_BASE ?? `http://localhost:${process.env.PB_PORT ?? '4173'}`;

async function insideDialog(page: Page, testid: string): Promise<boolean> {
  return page.evaluate(
    (id) => {
      const d = document.querySelector(`[data-testid="${id}"]`);
      return !!d && d.contains(document.activeElement);
    },
    testid,
  );
}

async function activeTestId(page: Page): Promise<string | null> {
  return page.evaluate(() => (document.activeElement as HTMLElement | null)?.dataset.testid ?? null);
}

test('save dialog: Tab cycles inside, Shift+Tab wraps, Esc returns focus to the opener', async ({ page }) => {
  await page.addInitScript(() => localStorage.setItem('pinboard.theme', 'light'));
  await page.goto(BASE);
  await page.getByTestId('board-uno').click();
  await page.getByTestId('shell').waitFor();

  // Opener: the Build tab, focused with the keyboard before Ctrl+S opens the save dialog.
  const opener = page.getByRole('tab', { name: 'Build' });
  await opener.focus();
  await page.keyboard.press('ControlOrMeta+s');
  await page.getByTestId('save-dialog').waitFor();

  // Autofocus lands on the name field.
  expect(await activeTestId(page)).toBe('project-name');

  for (let i = 0; i < 12; i++) {
    await page.keyboard.press('Tab');
    expect(await insideDialog(page, 'save-dialog'), `after Tab ${i + 1}`).toBe(true);
  }

  // Shift+Tab from the first element goes to the last (the primary submit button).
  await page.getByTestId('project-name').focus();
  await page.keyboard.press('Shift+Tab');
  expect(await activeTestId(page)).toBe('save-submit');
  expect(await insideDialog(page, 'save-dialog')).toBe(true);

  // Esc keeps its existing behaviour: the dialog closes and focus goes back to the opener.
  await page.keyboard.press('Escape');
  await page.getByTestId('save-dialog').waitFor({ state: 'detached' });
  await expect(opener).toBeFocused();
});

test('enable-program dialog: focus stays inside under repeated Tab', async ({ page }) => {
  await page.addInitScript(() => {
    localStorage.setItem('pinboard.theme', 'light');
    (window as unknown as { __pinboardMock: unknown }).__pinboardMock = { program_mode_enabled: null };
  });
  await page.goto(BASE);
  await page.getByTestId('board-uno').click();
  await page.getByTestId('shell').waitFor();
  await page.getByRole('tab', { name: 'Program' }).click();
  await page.getByTestId('enable-dialog').waitFor();

  for (let i = 0; i < 12; i++) {
    await page.keyboard.press('Tab');
    expect(await insideDialog(page, 'enable-dialog'), `after Tab ${i + 1}`).toBe(true);
  }
  await page.keyboard.press('Shift+Tab');
  expect(await insideDialog(page, 'enable-dialog')).toBe(true);
});
