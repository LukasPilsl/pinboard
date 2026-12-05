import { expect, test, type Page } from '@playwright/test';

const BASE = process.env.PB_BASE ?? `http://localhost:${process.env.PB_PORT ?? '4173'}`;
test.use({ deviceScaleFactor: 3 });
const KEY ='pinboard.palette.collapsed';
// Must match CATEGORY_ORDER / categoryLabel in src/lib/components/paletteOrder.ts for the categories that exist.
const HEADINGS = ['Wiring', 'Passive', 'Semiconductors', 'Input', 'Output', 'ICs', 'Power', 'Breadboards'];

async function open(page: Page, theme: 'light' | 'dark' = 'light', reset = true) {
  await page.addInitScript(
    ([t, r]) => {
      localStorage.setItem('pinboard.theme', t as string);
      // Clear once per test, not on reload, so persistence can be checked.
      if (r && !sessionStorage.getItem('palette-spec-init')) {
        localStorage.removeItem('pinboard.palette.collapsed');
        sessionStorage.setItem('palette-spec-init', '1');
      }
    },
    [theme, reset],
  );
  await page.goto(BASE);
  await page.getByTestId('board-uno').click();
  await page.getByTestId('components-panel').waitFor();
  await page.waitForFunction(() => Object.keys((window as any).__pinboard?.defs ?? {}).length > 0);
}

const headings = (page: Page) => page.locator('[data-testid="components-panel"] section > h3 button .sec-name').allTextContents();
const partCount = (page: Page) => page.locator('[data-testid^="part-"]').count();

test('sections follow the explicit order with friendly headings and counts', async ({ page }) => {
  await open(page);
  expect(await headings(page)).toEqual(HEADINGS);
  const counts = await page.locator('.count').allTextContents();
  const total = counts.reduce((a, c) => a + Number(c), 0);
  expect(total).toBe(await partCount(page));
});

test('click, Enter and Space collapse and expand; aria state follows', async ({ page }) => {
  await open(page);
  const out = page.getByTestId('section-output');
  const list = page.locator('#sec-output');
  await expect(out).toHaveAttribute('aria-expanded', 'true');
  await expect(out).toHaveAttribute('aria-controls', 'sec-output');
  await expect(list).toBeVisible();

  await out.click();
  await expect(out).toHaveAttribute('aria-expanded', 'false');
  await expect(list).toBeHidden();
  await out.click();
  await expect(list).toBeVisible();

  await out.focus();
  await page.keyboard.press('Enter');
  await expect(out).toHaveAttribute('aria-expanded', 'false');
  await expect(list).toBeHidden();
  await page.keyboard.press('Space');
  await expect(out).toHaveAttribute('aria-expanded', 'true');
  await expect(list).toBeVisible();
});

test('collapsed state persists across reload and is stored per category', async ({ page }) => {
  await open(page);
  await page.getByTestId('section-power').click();
  await page.getByTestId('section-input').click();
  expect(JSON.parse(await page.evaluate((k) => localStorage.getItem(k), KEY))).toEqual(['power', 'input']);
  await page.reload();
  await page.getByTestId('board-uno').click();
  await page.getByTestId('components-panel').waitFor();
  await expect(page.getByTestId('section-power')).toHaveAttribute('aria-expanded', 'false');
  await expect(page.getByTestId('section-input')).toHaveAttribute('aria-expanded', 'false');
  await expect(page.getByTestId('section-output')).toHaveAttribute('aria-expanded', 'true');
  await expect(page.locator('#sec-power')).toBeHidden();
});

test('search shows matches even inside collapsed sections, then restores the collapse', async ({ page }) => {
  await open(page);
  await page.getByTestId('section-output').click();
  await expect(page.locator('#sec-output')).toBeHidden();
  await page.getByTestId('search').fill('led');
  const led = page.locator('[data-testid^="part-part-led"]').first();
  await expect(led).toBeVisible();
  await expect(page.getByTestId('section-output')).toHaveAttribute('aria-expanded', 'true');
  await page.getByTestId('search').fill('');
  await expect(page.locator('#sec-output')).toBeHidden();
  await expect(page.getByTestId('section-output')).toHaveAttribute('aria-expanded', 'false');
});

test('a corrupt stored value falls back to everything expanded', async ({ page }) => {
  await page.addInitScript((k) => localStorage.setItem(k, '{not json'), KEY);
  await open(page, 'light', false);
  for (const c of ['wiring', 'output', 'breadboard']) await expect(page.getByTestId(`section-${c}`)).toHaveAttribute('aria-expanded', 'true');
});

test('every part stays reachable: all expanded by default, and expanding restores collapsed ones', async ({ page }) => {
  await open(page);
  const all = await partCount(page);
  expect(all).toBeGreaterThan(40);
  await page.getByTestId('section-passive').click();
  await expect(page.locator('#sec-passive')).toBeHidden();
  await page.getByTestId('section-passive').click();
  await expect(page.locator('[data-testid^="part-"]:visible')).toHaveCount(all);
});

for (const theme of ['light', 'dark'] as const) {
  test(`screenshots ${theme}`, async ({ page }) => {
    await open(page, theme);
    const panel = page.getByTestId('components-panel');
    await page.waitForTimeout(400);
    const scroll = await panel.evaluate((el) => ({ h: el.scrollHeight, c: el.clientHeight }));
    for (let i = 0, y = 0; y < scroll.h; i++, y += scroll.c - 80) {
      await panel.evaluate((el, top) => (el.scrollTop = top), y);
      await page.waitForTimeout(80);
      await panel.screenshot({ path: `shots/palette-scroll-${i}-${theme}.png` });
    }
    await panel.evaluate((el) => (el.scrollTop = 0));
    await page.getByTestId('section-output').click();
    await page.getByTestId('section-passive').click();
    await page.mouse.move(700, 400);
    await panel.screenshot({ path: `shots/palette-collapsed-${theme}.png` });
    await page.getByTestId('search').fill('r');
    await panel.screenshot({ path: `shots/palette-search-${theme}.png` });
    await page.getByTestId('search').fill('');
    await page.getByTestId('section-active').focus();
    await page.keyboard.press('Tab');
    await page.keyboard.press('Shift+Tab');
    await panel.screenshot({ path: `shots/palette-focus-${theme}.png` });
  });

  test(`run button states ${theme}`, async ({ page }) => {
    await open(page, theme);
    const run = page.getByRole('button', { name: 'Run' });
    await expect(run).toBeDisabled();
    await expect(run).toHaveAttribute('aria-disabled', 'true');
    await expect(run).toHaveCSS('cursor', 'not-allowed');
    const bar = page.locator('header').first();
    await page.mouse.move(700, 400);
    await bar.screenshot({ path: `shots/run-disabled-${theme}.png` });
    // Readable: label contrast on the disabled fill is >= 3:1.
    const ratio = await run.evaluate((el) => {
      const lum = (c: string) => {
        const [r, g, b] = c.match(/[\d.]+/g)!.slice(0, 3).map((v) => Number(v) / 255).map((v) => (v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4));
        return 0.2126 * r + 0.7152 * g + 0.0722 * b;
      };
      const cs = getComputedStyle(el);
      const [a, b] = [lum(cs.color), lum(cs.backgroundColor)].sort((x, y) => y - x);
      return (a + 0.05) / (b + 0.05) + 0 * Number(cs.opacity);
    });
    expect(ratio).toBeGreaterThanOrEqual(3);
    await expect(run).toHaveCSS('opacity', '1');

    await page.getByTestId('menu-button').click();
    await page.getByText('Templates').first().hover();
    await page.getByTestId('menu-template-blink_classic').click();
    await expect(run).toBeEnabled();
    await page.mouse.move(700, 400);
    await expect(run).toHaveCSS('background-color', theme === 'light' ? 'rgb(23, 120, 63)' : 'rgb(60, 207, 126)');
    await bar.screenshot({ path: `shots/run-enabled-${theme}.png` });
  });
}
