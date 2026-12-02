import { expect, test, type Page } from '@playwright/test';

// Real mouse events on the in-canvas input bar (the selected part's slider). The canvas must not
// capture those pointer events: a drag on the slider moves the value and the part stays selected.
const BASE = process.env.PB_BASE ?? `http://localhost:${process.env.PB_PORT ?? '4173'}`;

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
}

async function load(page: Page, id: string, parts: number) {
  await page.getByTestId('menu-button').click();
  await page.getByText('Templates').first().hover();
  await page.getByTestId(`menu-template-${id}`).click();
  await page.waitForFunction((n) => (window as any).__pinboard.parts.length === n, parts);
  await page.waitForTimeout(500);
  await page.getByRole('button', { name: 'Fit to view' }).click();
}

const screen = async (page: Page, mm: [number, number]) => {
  const c = page.getByTestId('canvas');
  const box = (await c.boundingBox())!;
  const k = Number(await c.getAttribute('data-zoom'));
  return [box.x + Number(await c.getAttribute('data-vx')) + mm[0] * k, box.y + Number(await c.getAttribute('data-vy')) + mm[1] * k] as const;
};

test('input bar slider receives real mouse drags and the part stays selected', async ({ page }) => {
  await open(page);
  await load(page, 'adc_read', 1);
  const knob = page.getByTestId('pot-knob');
  await expect(knob).toHaveAttribute('data-knob', '0.50');

  // Select the potentiometer with a real click on its body.
  const centre = await page.evaluate(() => {
    const p = (window as any).__pinboard;
    return p.geom(p.parts[0]).centre as [number, number];
  });
  const [x, y] = await screen(page, centre);
  await page.mouse.click(x, y);
  const partId = await page.evaluate(() => (window as any).__pinboard.parts[0].id as string);
  await expect(page.getByTestId('input-bar')).toBeVisible();
  await expect.poll(() => page.evaluate(() => (window as any).__pinboard.selection?.kind)).toBe('part');

  // Drag the slider thumb from mid-track to the right end with real mouse events.
  const slider = page.getByTestId('input-slider');
  const box = (await slider.boundingBox())!;
  const sy = box.y + box.height / 2;
  await page.mouse.move(box.x + box.width * 0.5, sy);
  await page.mouse.down();
  await page.mouse.move(box.x + box.width - 2, sy, { steps: 8 });
  await page.mouse.up();

  // The sim input was set (knob reads sim inputs), the bar shows the new value, and selection held.
  await expect(knob).toHaveAttribute('data-knob', '1.00');
  await expect(page.getByTestId('input-value')).toContainText('5.00 V');
  await expect(page.getByTestId('input-bar')).toBeVisible();
  const sel = await page.evaluate(() => (window as any).__pinboard.selection);
  expect(sel).toEqual({ kind: 'part', id: partId });
});
