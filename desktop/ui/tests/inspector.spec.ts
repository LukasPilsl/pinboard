import { expect, test } from '@playwright/test';

const BASE = process.env.PB_BASE ?? `http://localhost:${process.env.PB_PORT ?? '4173'}`;

test('part inspector: resistor value and LED colour, undoable', async ({ page }) => {
  await page.addInitScript(() => localStorage.setItem('pinboard.theme', 'dark'));
  await page.goto(BASE);
  await page.getByTestId('board-uno').click();
  await page.getByTestId('board-art').waitFor();
  await page.waitForFunction(() => (window as any).__pinboard?.ready);
  await page.evaluate(async () => {
    const s = (window as any).__pinboard;
    s.addBBFree('full');
    await s.addPart('led', s.bbs[0].id, 'b10', 0);
    await s.addPart('resistor', s.bbs[0].id, 'c14', 0);
  });
  await page.evaluate(() => window.dispatchEvent(new Event('pinboard:fit')));
  await page.waitForTimeout(300);

  // The resistor was placed last, so it is selected.
  const sel = page.getByTestId('part-resistance');
  await expect(sel).toBeVisible();
  await sel.selectOption('4700');
  const ohms = () => page.evaluate(() => (window as any).__pinboard.parts.find((p: any) => p.component === 'resistor').props.resistance_ohm);
  expect(await ohms()).toBe(4700);
  expect(await page.evaluate(() => (window as any).__pinboard.project().components.find((c: any) => c.component === 'resistor').resistance_ohm)).toBe(4700);
  await page.screenshot({ path: 'shots/inspector-resistor.png' });
  await page.evaluate(() => (window as any).__pinboard.undo());
  expect(await ohms()).toBeUndefined();

  await page.evaluate(() => {
    const s = (window as any).__pinboard;
    s.selection = { kind: 'part', id: s.parts.find((p: any) => p.component === 'led').id };
  });
  await page.getByTestId('led-color-blue').click();
  expect(await page.evaluate(() => (window as any).__pinboard.parts.find((p: any) => p.component === 'led').props.color)).toBe('blue');
  await page.screenshot({ path: 'shots/inspector-led.png' });
});
