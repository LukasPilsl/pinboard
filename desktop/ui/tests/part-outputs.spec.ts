import { expect, test, type Page } from '@playwright/test';

// Browser mode: the mock sim feeds `part_outputs`; the part art must receive them at any zoom.
const BASE = process.env.PB_BASE ?? `http://localhost:${process.env.PB_PORT ?? '4173'}`;
type W = { __mockSim: { partOutputs: Record<string, Record<string, number>>; seek(s: number): void } };

async function open(page: Page) {
  await page.addInitScript(() => {
    localStorage.setItem('pinboard.theme', 'light');
    (window as unknown as { __pinboardMock: unknown }).__pinboardMock = { program_mode_enabled: true };
  });
  await page.goto(BASE);
  await page.getByTestId('board-uno').click();
  await page.getByTestId('board-art').waitFor();
  await page.waitForFunction(() => (window as any).__pinboard?.ready && (window as any).__pinboard.boardPins.length > 0);
  await page.waitForTimeout(300);
  await page.getByTestId('menu-button').click();
  await page.getByText('Templates').first().hover();
  await page.getByTestId('menu-template-blink_classic').click();
  await expect(page.getByTestId('toast').first()).toContainText('Loaded Blink - press Run');
  await page.waitForFunction(() => (window as any).__pinboard.parts.length === 2);
  await page.waitForTimeout(500);
  await page.getByRole('button', { name: 'Fit to view' }).click();
}
const outputs = async (page: Page) => JSON.parse((await page.locator('[data-part="led1"]').getAttribute('data-outputs')) ?? '{}');
const feed = (page: Page, o: Record<string, Record<string, number>>) => page.evaluate((v) => ((window as unknown as W).__mockSim.partOutputs = v), o);

test('part art receives part_outputs, merged with legacy brightness, at zoom 1 and 3', async ({ page }) => {
  await open(page);
  await page.getByRole('button', { name: 'Run', exact: true }).click();
  await expect(page.getByTestId('run-state')).toHaveText('Running');
  const c = page.getByTestId('canvas');
  while (Number(await c.getAttribute('data-zoom')) > 1) await page.getByRole('button', { name: 'Zoom out' }).click();
  await feed(page, { led1: { rpm: 42, sounding: 1 } });
  await expect.poll(async () => (await outputs(page)).rpm).toBe(42);
  expect((await outputs(page)).sounding).toBe(1);
  expect((await outputs(page)).brightness).toBeDefined(); // legacy LED path intact

  while (Number(await c.getAttribute('data-zoom')) < 3) await page.getByRole('button', { name: 'Zoom in' }).click();
  await feed(page, { led1: { rpm: 99 } });
  await expect.poll(async () => (await outputs(page)).rpm).toBe(99);
  expect((await outputs(page)).sounding).toBeUndefined();

  // Stop resets: outputs return to idle.
  await page.getByRole('button', { name: 'Stop' }).click();
  await expect.poll(async () => (await outputs(page)).rpm).toBeUndefined();
});
