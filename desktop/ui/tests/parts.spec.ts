import { expect, test, type Page } from '@playwright/test';

const BASE = process.env.PB_BASE ?? `http://localhost:${process.env.PB_PORT ?? '4173'}`;

/** Screen position of a hole, from the canvas view and the store (world mm). */
async function holeAt(page: Page, bb: number, hole: string) {
  const mm = await page.evaluate(([b, h]) => (window as any).__pinboard.holeMm(b, h), [bb, hole] as const);
  const c = page.getByTestId('canvas');
  const box = (await c.boundingBox())!;
  const k = Number(await c.getAttribute('data-zoom'));
  const vx = Number(await c.getAttribute('data-vx'));
  const vy = Number(await c.getAttribute('data-vy'));
  return { x: box.x + vx + mm[0] * k, y: box.y + vy + mm[1] * k };
}
const count = (page: Page, what: 'parts' | 'bbs') => page.evaluate((w) => (window as any).__pinboard[w].length, what);
const store = (page: Page, expr: string) => page.evaluate((e) => new Function('s', `return ${e}`)((window as any).__pinboard), expr);

async function zoomTo(page: Page, at: { x: number; y: number }, target: number) {
  const zoom = async () => Number(await page.getByTestId('canvas').getAttribute('data-zoom'));
  await page.mouse.move(at.x, at.y);
  for (let i = 0; i < 40 && Math.abs(Math.log((await zoom()) / target)) > 0.04; i++) {
    const f = Math.log(target / (await zoom()));
    await page.mouse.wheel(0, -Math.max(-400, Math.min(400, f / 0.0018)));
    await page.waitForTimeout(30);
  }
}

for (const theme of ['light', 'dark'] as const) {
  test(`breadboard and parts ${theme}`, async ({ page }) => {
    await page.addInitScript((t) => localStorage.setItem('pinboard.theme', t), theme);
    await page.goto(BASE);
    await page.getByTestId('board-uno').click();
    await page.getByTestId('board-art').waitFor();
    await page.waitForFunction(() => (window as any).__pinboard?.ready);
    await page.waitForTimeout(400);
    const cbox = (await page.getByTestId('canvas').boundingBox())!;

    // Panel lists real parts (no jumper) grouped by category; search filters.
    await expect(page.getByTestId('part-part-led')).toBeVisible();
    await expect(page.getByTestId('part-part-jumper')).toHaveCount(0);
    await expect(page.getByTestId('part-bb-full')).toBeVisible();
    await page.screenshot({ path: `shots/parts-panel-${theme}.png` });
    await page.getByTestId('search').fill('resis');
    await expect(page.getByTestId('part-part-led')).toHaveCount(0);
    await expect(page.getByTestId('part-part-resistor')).toBeVisible();
    await page.getByTestId('search').fill('');

    // Templates flyout opens on hover.
    await page.getByTestId('templates-row').hover();
    await expect(page.getByTestId('templates-flyout')).toBeVisible();
    await page.screenshot({ path: `shots/parts-templates-${theme}.png` });
    await page.mouse.move(cbox.x + 400, cbox.y + 400);
    await expect(page.getByTestId('templates-flyout')).toHaveCount(0);

    // Place a breadboard: click-arm, ghost follows the cursor, click drops it right of the board.
    for (let i = 0; i < 5; i++) await page.getByLabel('Zoom out').click();
    await page.getByTestId('part-bb-full').click();
    await page.mouse.move(cbox.x + cbox.width * 0.5, cbox.y + cbox.height * 0.8);
    await page.mouse.move(cbox.x + cbox.width * 0.52, cbox.y + cbox.height * 0.85);
    await page.screenshot({ path: `shots/parts-bb-ghost-${theme}.png` });
    await page.mouse.click(cbox.x + cbox.width * 0.52, cbox.y + cbox.height * 0.85);
    await expect(page.getByTestId('breadboard')).toHaveCount(1);
    await page.keyboard.press('Escape');
    await page.evaluate(() => window.dispatchEvent(new Event('pinboard:fit')));
    await page.waitForTimeout(300);
    await page.screenshot({ path: `shots/parts-bb-placed-${theme}.png` });
    const bb = (await store(page, 's.bbs[0].id')) as number;
    // Zoom in so holes and parts are readable.
    await zoomTo(page, await holeAt(page, bb, 'e12'), 22);

    // Drag the LED from the panel onto b10 (drop snaps to the hole).
    // The palette is longer than the viewport and may be scrolled: bring the item into view first.
    await page.getByTestId('part-part-led').scrollIntoViewIfNeeded();
    const led = (await page.getByTestId('part-part-led').boundingBox())!;
    await page.mouse.move(led.x + 40, led.y + 20);
    await page.mouse.down();
    const h1 = await holeAt(page, bb, 'b10');
    await page.mouse.move(h1.x - 60, h1.y - 30, { steps: 6 });
    await page.mouse.move(h1.x + 2, h1.y + 1, { steps: 6 });
    await page.screenshot({ path: `shots/parts-led-drag-${theme}.png` });
    await page.mouse.up();
    await expect(page.getByTestId('part')).toHaveCount(1);
    expect(await store(page, 's.parts[0].hole')).toBe('b10');

    // Click-arm the resistor and place it at c14.
    await page.getByTestId('part-part-resistor').click();
    const h2 = await holeAt(page, bb, 'c14');
    await page.mouse.move(h2.x + 3, h2.y + 2, { steps: 4 });
    await page.mouse.click(h2.x + 3, h2.y + 2);
    await expect(page.getByTestId('part')).toHaveCount(2);
    await page.keyboard.press('Escape');

    // Light the LED, hover its anode for the tooltip.
    await page.evaluate(() => ((window as any).__pinboard.lit = { led1: true }));
    const pin = await holeAt(page, bb, 'b10');
    await page.mouse.move(pin.x + 1, pin.y + 1);
    await page.waitForTimeout(120);
    await expect(page.getByTestId('part-tip')).toContainText('anode');
    await page.screenshot({ path: `shots/parts-placed-${theme}.png` });
    await page.evaluate(() => ((window as any).__pinboard.lit = {}));

    // Select the resistor and rotate it with R.
    const r = await holeAt(page, bb, 'c16');
    await page.mouse.click(r.x, r.y);
    const before = (await store(page, 's.parts[1].rot')) as number;
    await page.keyboard.press('r');
    const after = (await store(page, 's.parts[1].rot')) as number;
    expect(after).toBe((before + 1) % 4);
    await page.screenshot({ path: `shots/parts-rotated-${theme}.png` });

    // Undo / redo through the top bar.
    await page.getByLabel('Undo').click();
    expect(await store(page, 's.parts[1].rot')).toBe(before);
    await page.getByLabel('Redo').click();
    expect(await store(page, 's.parts[1].rot')).toBe(after);

    // Duplicate and delete the selected part.
    await page.keyboard.press('Control+d');
    await expect.poll(() => count(page, 'parts')).toBe(3);
    await page.keyboard.press('Delete');
    await expect.poll(() => count(page, 'parts')).toBe(2);
    await page.getByLabel('Undo').click();
    await expect.poll(() => count(page, 'parts')).toBe(3);
    await page.getByLabel('Undo').click();
    await page.getByLabel('Undo').click();
    await expect.poll(() => count(page, 'parts')).toBe(2);

    // Short circuit: an LED turned 90 degrees at b4 has both legs in one strip.
    await page.getByTestId('part-part-led').click();
    await page.keyboard.press('r');
    const h3 = await holeAt(page, bb, 'a22');
    await page.mouse.move(h3.x + 2, h3.y, { steps: 3 });
    await page.screenshot({ path: `shots/parts-short-ghost-${theme}.png` });
    await page.mouse.click(h3.x + 2, h3.y);
    await expect(page.getByTestId('toast').first()).toContainText('LED legs share a strip');
    await page.keyboard.press('Escape');
    await page.getByLabel('Check circuit').click();
    await expect(page.getByTestId('check-results')).toContainText('LED legs share a strip');
    await expect(page.getByTestId('hole-ring').first()).toBeVisible();
    await page.mouse.move(cbox.x + 20, cbox.y + cbox.height - 20);
    await page.waitForTimeout(250);
    await page.screenshot({ path: `shots/parts-short-${theme}.png` });
  });
}

test('multi-breadboard with rotation', async ({ page }) => {
  await page.goto(BASE);
  await page.getByTestId('board-uno').click();
  await page.waitForFunction(() => (window as any).__pinboard?.ready);
  for (let i = 0; i < 5; i++) await page.getByLabel('Zoom out').click();
  await page.getByTestId('part-bb-full').click();
  const box = (await page.getByTestId('canvas').boundingBox())!;
  await page.mouse.move(box.x + box.width * 0.52, box.y + box.height * 0.85);
  await page.mouse.click(box.x + box.width * 0.52, box.y + box.height * 0.85);
  await page.getByTestId('part-bb-half').click();
  await page.keyboard.press('r');
  await page.mouse.move(box.x + box.width * 0.12, box.y + box.height * 0.4);
  await page.mouse.click(box.x + box.width * 0.12, box.y + box.height * 0.4);
  await expect(page.getByTestId('breadboard')).toHaveCount(2);
  expect(await store(page, 's.bbs.map((b) => b.rot)')).toEqual([0, 1]);
  await page.keyboard.press('Escape');
  await page.evaluate(() => window.dispatchEvent(new Event('pinboard:fit')));
  await page.waitForTimeout(300);
  await page.screenshot({ path: 'shots/parts-two-breadboards.png' });
  // Overlap with the board is refused.
  await page.getByTestId('part-bb-mini').click();
  await page.mouse.move(box.x + box.width * 0.5, box.y + box.height * 0.45);
  await page.mouse.click(box.x + box.width * 0.5, box.y + box.height * 0.45);
  await expect(page.getByTestId('breadboard')).toHaveCount(2);
  await expect(page.getByTestId('toast').first()).toContainText('overlap');
});
