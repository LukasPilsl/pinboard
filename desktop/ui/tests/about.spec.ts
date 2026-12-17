import { expect, test, type Page } from '@playwright/test';

test.use({ deviceScaleFactor: 3 });
const BASE = process.env.PB_BASE ?? `http://localhost:${process.env.PB_PORT ?? '4173'}`;

async function openAbout(page: Page, theme: 'light' | 'dark') {
  await page.addInitScript((t) => localStorage.setItem('pinboard.theme', t), theme);
  await page.goto(BASE);
  await page.getByTestId('board-uno').click();
  await page.getByTestId('shell').waitFor();
  await page.getByTestId('menu-button').click();
  await page.getByTestId('menu-about').click();
  await expect(page.getByTestId('about-dialog')).toBeVisible();
}

test('about: version, tagline, licence summary and disclaimer; Esc closes and focus returns to the menu button', async ({ page }) => {
  await openAbout(page, 'light');
  const d = page.getByTestId('about-dialog');
  await expect(d).toHaveAttribute('aria-modal', 'true');
  await expect(d).toContainText('Pinboard — a circuit simulator for Arduino boards');
  await expect(page.getByTestId('about-version')).toHaveText('Version 0.1.1');
  await expect(page.getByTestId('about-licence')).toContainText('GPL-3.0');
  await expect(page.getByTestId('about-licence')).toContainText('MIT OR Apache-2.0');
  await expect(page.getByTestId('about-disclaimer')).toContainText(
    'Arduino is a registered trademark of Arduino S.r.l./Arduino SA. Pinboard is not affiliated with or endorsed by Arduino',
  );
  await expect(page.getByTestId('about-repo')).toHaveText('https://github.com/lukaspilsl/pinboard');
  await page.screenshot({ path: 'shots/about-light.png' });
  await page.keyboard.press('Escape');
  await expect(d).toHaveCount(0);
  await expect(page.getByTestId('menu-button')).toBeFocused();
});

test('about: licences panel renders the bundled texts and scrolls', async ({ page }) => {
  await openAbout(page, 'dark');
  await page.getByTestId('about-licences').click();
  const text = page.getByTestId('licences-text');
  await expect(text).toContainText('Third-party');
  const m = await text.evaluate((el) => ({ sh: el.scrollHeight, ch: el.clientHeight }));
  expect(m.sh).toBeGreaterThan(m.ch * 2);
  await text.evaluate((el) => (el.scrollTop = 600));
  expect(await text.evaluate((el) => el.scrollTop)).toBeGreaterThan(0);
  await page.screenshot({ path: 'shots/about-licences-dark.png' });
  await page.getByTestId('licences-tab-monaco').click();
  await expect(text).toContainText('THIRD-PARTY SOFTWARE NOTICES');
  await page.getByTestId('licences-tab-lgpl').click();
  await expect(text).toContainText('GNU LESSER GENERAL PUBLIC LICENSE');
  await expect(text).toContainText('Version 2.1, February 1999');
  await page.getByTestId('licences-tab-avr-libc').click();
  await expect(text).toContainText('AVR-LibC are licensed with a Modified BSD License');
  await page.getByTestId('licences-tab-notice').click();
  await expect(text).toContainText('Pinboard');
  await page.getByTestId('licences-back').click();
  await expect(page.getByTestId('about-version')).toBeVisible();
  await page.screenshot({ path: 'shots/about-dark.png' });
  await page.getByTestId('about-close').click();
  await expect(page.getByTestId('about-dialog')).toHaveCount(0);
});

test('about: Tab stays inside the dialog', async ({ page }) => {
  await openAbout(page, 'light');
  for (let i = 0; i < 6; i++) {
    await page.keyboard.press('Tab');
    expect(await page.evaluate(() => !!document.querySelector('[data-testid="about-dialog"]')?.contains(document.activeElement))).toBe(true);
  }
});
