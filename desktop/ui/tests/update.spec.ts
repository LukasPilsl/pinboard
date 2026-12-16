import { expect, test, type Page } from '@playwright/test';

const BASE = process.env.PB_BASE ?? `http://localhost:${process.env.PB_PORT ?? '4173'}`;
const API = 'https://api.github.com/repos/LukasPilsl/pinboard/releases**';
const rel = (tag: string) => ({ tag_name: tag, draft: false, html_url: `https://github.com/LukasPilsl/pinboard/releases/tag/${tag}` });

async function start(page: Page, opts: { web?: boolean; setting?: '0' } = {}) {
  await page.addInitScript(
    ([web, setting]) => {
      if (web) localStorage.setItem('pinboard.updateCheck.web', '1');
      if (setting) localStorage.setItem('pinboard.updateCheck', setting);
    },
    [opts.web ?? true, opts.setting ?? null] as const,
  );
  await page.goto(BASE);
  await page.getByTestId('board-uno').click();
  await page.getByTestId('shell').waitFor();
}

async function openAbout(page: Page) {
  await page.getByTestId('menu-button').click();
  await page.getByTestId('menu-about').click();
}

test('newer release shows the pill, opens the release page, dismisses', async ({ page, context }) => {
  const errors: string[] = [];
  page.on('console', (m) => m.type() === 'error' && errors.push(m.text()));
  let calls = 0;
  await page.route(API, (r) => {
    calls++;
    return r.fulfill({ json: [rel('v0.1.0'), rel('v0.2.0')] });
  });
  await start(page);
  const pill = page.getByTestId('update-pill');
  await expect(pill).toContainText('Update available: v0.2.0', { timeout: 8000 });
  await expect(page.getByTestId('update-open')).toHaveAttribute('aria-label', /Update available: v0\.2\.0/);
  const popup = context.waitForEvent('page');
  await page.getByTestId('update-open').click();
  expect((await popup).url()).toContain('github.com/LukasPilsl/pinboard/releases/tag/v0.2.0');
  await page.getByTestId('update-dismiss').click();
  await expect(pill).toHaveCount(0);
  expect(calls).toBe(1);
  expect(errors).toEqual([]);
});

test('up to date shows no pill; About reports it', async ({ page }) => {
  await page.route(API, (r) => r.fulfill({ json: [rel('v0.1.0')] }));
  await start(page);
  await page.waitForTimeout(3600);
  await expect(page.getByTestId('update-pill')).toHaveCount(0);
  await openAbout(page);
  await page.getByTestId('about-check-update').click();
  await expect(page.getByTestId('about-update-result')).toHaveText('You are up to date.');
});

test('offline is silent on startup, explicit in About', async ({ page }) => {
  await page.route(API, (r) => r.abort());
  await start(page);
  await page.waitForTimeout(3600);
  await expect(page.getByTestId('update-pill')).toHaveCount(0);
  await openAbout(page);
  await page.getByTestId('about-check-update').click();
  await expect(page.getByTestId('about-update-result')).toHaveText('Could not check for updates.');
});

test('rate limit (403) is silent', async ({ page }) => {
  await page.route(API, (r) => r.fulfill({ status: 403, json: { message: 'rate limit' } }));
  await start(page);
  await page.waitForTimeout(3600);
  await expect(page.getByTestId('update-pill')).toHaveCount(0);
});

test('setting off: no request on startup; toggle persists', async ({ page }) => {
  let calls = 0;
  await page.route(API, (r) => {
    calls++;
    return r.fulfill({ json: [rel('v0.2.0')] });
  });
  await start(page, { setting: '0' });
  await page.waitForTimeout(3600);
  expect(calls).toBe(0);
  await openAbout(page);
  const box = page.getByTestId('about-update-setting');
  await expect(box).not.toBeChecked();
  await box.check();
  expect(await page.evaluate(() => localStorage.getItem('pinboard.updateCheck'))).toBe('1');
});

test('plain browser mode makes no request', async ({ page }) => {
  let calls = 0;
  await page.route(API, (r) => {
    calls++;
    return r.fulfill({ json: [rel('v0.2.0')] });
  });
  await start(page, { web: false });
  await page.waitForTimeout(3600);
  expect(calls).toBe(0);
  await expect(page.getByTestId('update-pill')).toHaveCount(0);
});
