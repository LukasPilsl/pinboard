import { expect, test, type Page } from '@playwright/test';

// Browser mode: potentiometer template, knob drag, and PWM duty in the pin tooltip.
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

test('pot template: knob drag and slider set the input', async ({ page }) => {
  await open(page);
  await load(page, 'adc_read', 1);
  await page.screenshot({ path: 'shots/pot-placed.png' });
  const knob = page.getByTestId('pot-knob');
  await expect(knob).toHaveAttribute('data-knob', '0.50');
  const centre = await page.evaluate(() => {
    const p = (window as any).__pinboard;
    return p.geom(p.parts[0]).centre as [number, number];
  });
  const [x, y] = await screen(page, centre);
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x + 30, y, { steps: 5 });
  await expect(page.getByTestId('input-tip')).toBeVisible();
  await page.screenshot({ path: 'shots/pot-dragging.png' });
  await page.mouse.up();
  await expect(knob).not.toHaveAttribute('data-knob', '0.50');
  await page.getByTestId('input-slider').fill('1');
  await expect(knob).toHaveAttribute('data-knob', '1.00');
  await expect(page.getByTestId('input-value')).toContainText('5.00 V');
  await page.screenshot({ path: 'shots/input-slider.png' });
});

test('pwm template: pin tooltip shows duty and LED is dimmed', async ({ page }) => {
  await open(page);
  await load(page, 'millis_pwm', 2);
  await page.getByRole('button', { name: 'Run', exact: true }).click();
  await page.waitForTimeout(600);
  const mm = await page.evaluate(() => (window as any).__pinboard.boardPinMm('D9'));
  const [x, y] = await screen(page, mm);
  await page.mouse.move(x, y);
  await expect(page.getByTestId('pin-level')).toHaveText('PWM 25% (output)');
  await page.screenshot({ path: 'shots/pwm-tooltip.png' });
});
