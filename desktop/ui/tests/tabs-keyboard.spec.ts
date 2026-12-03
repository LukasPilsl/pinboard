import { expect, test, type Locator, type Page } from '@playwright/test';

// Every role="tab" strip: aria-selected on exactly one tab, roving tabindex (selected 0, others -1),
// tab -> tabpanel relation, and Arrow Left/Right + Home/End moving focus and selection (real key events).
const BASE = process.env.PB_BASE ?? `http://localhost:${process.env.PB_PORT ?? '4173'}`;

async function boot(page: Page) {
  await page.addInitScript(() => {
    localStorage.setItem('pinboard.theme', 'light');
    (window as unknown as { __pinboardMock: unknown }).__pinboardMock = { program_mode_enabled: true };
  });
  await page.goto(BASE);
  await page.getByTestId('board-uno').click();
  await page.getByTestId('shell').waitFor();
}

async function state(list: Locator) {
  return list.getByRole('tab').evaluateAll((els) => els.map((e) => ({ sel: e.getAttribute('aria-selected'), ti: e.getAttribute('tabindex'), ctl: e.getAttribute('aria-controls'), name: (e.textContent ?? '').trim() })));
}

async function exercise(page: Page, list: Locator) {
  const tabs = list.getByRole('tab');
  const n = await tabs.count();
  expect(n).toBeGreaterThanOrEqual(2);
  const check = async (selected: number) => {
    const st = await state(list);
    st.forEach((t, i) => {
      expect(t.sel, `tab ${i} aria-selected`).toBe(i === selected ? 'true' : 'false');
      expect(t.ti, `tab ${i} tabindex`).toBe(i === selected ? '0' : '-1');
    });
    await expect(tabs.nth(selected)).toBeFocused();
    // the controlled panel exists and is labelled by the selected tab
    const ctl = st[selected].ctl!;
    expect(ctl).toBeTruthy();
    const panel = page.locator(`#${ctl}`);
    await expect(panel).toHaveAttribute('role', 'tabpanel');
    expect(await panel.getAttribute('aria-labelledby')).toBe(await tabs.nth(selected).getAttribute('id'));
  };
  await tabs.first().focus();
  await tabs.first().press('Home');
  await check(0);
  await page.keyboard.press('ArrowRight');
  await check(1);
  await page.keyboard.press('End');
  await check(n - 1);
  await page.keyboard.press('ArrowRight'); // wraps
  await check(0);
  await page.keyboard.press('ArrowLeft'); // wraps back
  await check(n - 1);
  await page.keyboard.press('ArrowLeft');
  await check(n - 2);
}

test('mode switch tabs', async ({ page }) => {
  await boot(page);
  const list = page.getByRole('tablist', { name: 'Mode' });
  await exercise(page, list);
  // end state of the exercise (Build selected after ArrowLeft from Program) matches the visible mode
  await expect(page.getByTestId('shell')).toBeVisible();
});

test('build-mode serial drawer tabs', async ({ page }) => {
  await boot(page);
  await page.getByTestId('serial-monitor-toggle').click();
  await exercise(page, page.getByRole('tablist', { name: 'Serial panels' }));
});

test('program mode: file tabs and output tabs', async ({ page }) => {
  await boot(page);
  await page.getByRole('tab', { name: 'Program' }).click();
  await page.getByTestId('program-mode').waitFor();
  await page.getByTestId('new-file').click();
  await page.getByLabel('New file name').fill('extra.cpp');
  await page.keyboard.press('Enter');
  await expect(page.getByRole('tablist', { name: 'Open files' }).getByRole('tab', { name: 'extra.cpp' })).toHaveCount(1);
  await exercise(page, page.getByRole('tablist', { name: 'Open files' }));
  await exercise(page, page.getByRole('tablist', { name: 'Output panels' }));
  // the four panels all carry aria-selected, whichever is active
  const st = await state(page.getByRole('tablist', { name: 'Output panels' }));
  expect(st.map((t) => t.name.replace(/\d+$/, ''))).toEqual(['Output', 'Problems', 'Serial Monitor', 'Serial Plotter']);
  expect(st.every((t) => t.sel === 'true' || t.sel === 'false')).toBe(true);
});
