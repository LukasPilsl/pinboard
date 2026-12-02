import { expect, test, type Page } from '@playwright/test';

// Browser mode: api.ts mocks drive a deterministic Blink (D13 toggles every 1 simulated s).
const BASE = process.env.PB_BASE ?? `http://localhost:${process.env.PB_PORT ?? '4173'}`;
type W = {
  __pinboard: any;
  __mockSim: { seek(s: number): void; speed: number; running: boolean; isPressed(id: string): boolean; simSeconds: number };
  __pbConnect?: (c: boolean) => void;
};

async function open(page: Page, theme = 'light') {
  await page.addInitScript((t) => {
    localStorage.setItem('pinboard.theme', t);
    (window as unknown as { __pinboardMock: unknown }).__pinboardMock = { program_mode_enabled: true };
  }, theme);
  await page.goto(BASE);
  await page.getByTestId('board-uno').click();
  await page.getByTestId('board-art').waitFor();
  await page.waitForFunction(() => (window as any).__pinboard?.ready && (window as any).__pinboard.boardPins.length > 0);
  await page.waitForTimeout(300);
}
async function loadBlink(page: Page) {
  await page.getByTestId('menu-button').click();
  await page.getByText('Templates').first().hover();
  await page.getByTestId('menu-template-blink_classic').click();
  await expect(page.getByTestId('toast').first()).toContainText('Loaded Blink - press Run');
  await page.waitForFunction(() => (window as any).__pinboard.parts.length === 2);
}
const seek = async (page: Page, s: number) => {
  await page.evaluate((t) => (window as unknown as W).__mockSim.seek(t), s);
  await page.waitForTimeout(500); // LED easing
};
const setSpeed = async (page: Page, pos: number) => {
  await page.getByTestId('speed-slider').fill(String(pos));
  await page.waitForTimeout(150);
};

test('run is disabled until a program is loaded', async ({ page }) => {
  await open(page);
  await expect(page.getByRole('button', { name: 'Run', exact: true })).toBeDisabled();
  await expect(page.getByTestId('run-state')).toHaveText('Stopped');
  await page.screenshot({ path: 'shots/sim-no-program.png' });
});

test('blink template: LED and board L follow D13', async ({ page }) => {
  await open(page);
  await loadBlink(page);
  await page.waitForTimeout(500); // schematic sync debounce
  await page.screenshot({ path: 'shots/sim-loaded.png' });
  const run = page.getByRole('button', { name: 'Run', exact: true });
  await expect(run).toBeEnabled();
  await run.click();
  await expect(page.getByTestId('run-state')).toHaveText('Running');
  await page.getByRole('button', { name: 'Stop' }).click();
  await expect(page.getByTestId('run-state')).toHaveText('Stopped');

  await page.getByRole('button', { name: 'Fit to view' }).click();
  await seek(page, 1.5); // D13 low
  await expect(page.locator('[data-part="led1"]')).toHaveAttribute('data-lit', 'false');
  await expect(page.getByTestId('led-L')).toHaveAttribute('data-lit', 'false');
  await page.screenshot({ path: 'shots/sim-led-off.png' });

  await seek(page, 0.5); // D13 high
  await expect(page.locator('[data-part="led1"]')).toHaveAttribute('data-lit', 'true');
  await expect(page.getByTestId('led-L')).toHaveAttribute('data-lit', 'true');
  expect(Number(await page.locator('[data-part="led1"]').getAttribute('data-level'))).toBeGreaterThan(0.95);
  await page.screenshot({ path: 'shots/sim-led-on.png' });

  // Pin tooltip shows the level.
  const mm = await page.evaluate(() => (window as unknown as W).__pinboard.boardPinMm('D13'));
  const c = page.getByTestId('canvas');
  const box = (await c.boundingBox())!;
  const k = Number(await c.getAttribute('data-zoom'));
  await page.mouse.move(box.x + Number(await c.getAttribute('data-vx')) + mm[0] * k, box.y + Number(await c.getAttribute('data-vy')) + mm[1] * k);
  await expect(page.getByTestId('pin-level')).toHaveText('HIGH (output)');
  await page.screenshot({ path: 'shots/sim-pin-tip.png' });

  await expect(page.getByRole('button', { name: 'Reset' })).toHaveCount(0);
});

test('pause freezes, resume continues, stop resets to dark', async ({ page }) => {
  await open(page);
  await loadBlink(page);
  await page.getByRole('button', { name: 'Fit to view' }).click();
  await page.getByRole('button', { name: 'Run', exact: true }).click();
  await expect(page.getByTestId('run-state')).toHaveText('Running');
  await expect(page.getByRole('button', { name: 'Pause' })).toBeVisible();
  await page.screenshot({ path: 'shots/sim-running.png' });
  await page.getByRole('button', { name: 'Pause' }).click();
  await seek(page, 0.5); // paused with D13 high
  await expect(page.getByTestId('run-state')).toHaveText('Paused');
  await expect(page.getByRole('button', { name: 'Run', exact: true })).toBeVisible();
  const t0 = await page.evaluate(() => (window as unknown as W).__mockSim.simSeconds);
  await page.waitForTimeout(400);
  expect(await page.evaluate(() => (window as unknown as W).__mockSim.simSeconds)).toBe(t0);
  await expect(page.locator('[data-part="led1"]')).toHaveAttribute('data-lit', 'true'); // holds its last state
  await page.screenshot({ path: 'shots/sim-paused.png' });
  await page.getByRole('button', { name: 'Run', exact: true }).click(); // resume
  await page.waitForTimeout(300);
  expect(await page.evaluate(() => (window as unknown as W).__mockSim.simSeconds)).toBeGreaterThan(t0);
  await page.getByRole('button', { name: 'Stop' }).click();
  // Read straight after the click, no waiting: a stale eased brightness would still show the LED lit here.
  const litRightAfterStop = await page.evaluate(() => document.querySelector('[data-part="led1"]')?.getAttribute('data-lit'));
  expect(litRightAfterStop).toBe('false');
  await expect(page.getByTestId('run-state')).toHaveText('Stopped');
  await expect(page.locator('[data-part="led1"]')).toHaveAttribute('data-lit', 'false');
  await expect(page.getByTestId('led-L')).toHaveAttribute('data-lit', 'false');
  expect(await page.evaluate(() => (window as unknown as W).__mockSim.simSeconds)).toBe(0);
  await expect(page.getByTestId('sim-time')).toContainText('t = 0.00 s');
  await page.screenshot({ path: 'shots/sim-stopped.png' });
});

test('Escape is always marked handled (keeps macOS full screen)', async ({ page }) => {
  await open(page);
  const prevented = await page.evaluate(() => {
    const e = new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true });
    document.body.dispatchEvent(e);
    return e.defaultPrevented;
  });
  expect(prevented).toBe(true);
});

test('running blink animates', async ({ page }) => {
  await open(page, 'dark');
  await loadBlink(page);
  await page.getByRole('button', { name: 'Run', exact: true }).click();
  const seen = new Set<string>();
  for (let i = 0; i < 40 && seen.size < 2; i++) {
    seen.add((await page.getByTestId('led-L').getAttribute('data-lit')) ?? '');
    await page.waitForTimeout(100);
  }
  expect(seen.size).toBe(2); // L both lit and dark while running at 1x
  await expect(page.getByTestId('sim-time')).toContainText('1.0×');
  await page.screenshot({ path: 'shots/sim-running.png' });
});

test('status bar shows achieved speed and warns when CPU-limited', async ({ page }) => {
  await open(page);
  await loadBlink(page);
  await page.getByRole('button', { name: 'Run', exact: true }).click();
  await setSpeed(page, 1000);
  await expect(page.getByTestId('sim-time')).toContainText('at 10×');
  await expect(page.getByTestId('sim-time')).toHaveAttribute('data-limited', 'false');
  await page.evaluate(() => ((window as unknown as { __mockSim: { maxMcycles: number } }).__mockSim.maxMcycles = 16));
  await expect(page.getByTestId('sim-time')).toContainText('at 1.0× (10× requested)');
  await expect(page.getByTestId('sim-time')).toHaveAttribute('data-limited', 'true');
  await expect(page.getByTestId('sim-time')).toHaveAttribute('title', 'limited by CPU');
  await page.screenshot({ path: 'shots/sim-speed-limited.png', clip: { x: 0, y: 740, width: 1280, height: 60 } });
});

test('speed slider 0.01x / 1x / 10x', async ({ page }) => {
  await open(page);
  await loadBlink(page);
  await page.getByRole('button', { name: 'Run', exact: true }).click();
  for (const [pos, text, speed, name] of [[0, '0.01×', 0.01, '001x'], [667, '1.0×', 1, '1x'], [1000, '10×', 10, '10x']] as const) {
    await setSpeed(page, pos);
    await expect(page.getByTestId('speed-value')).toHaveText(text);
    const got = await page.evaluate(() => (window as unknown as W).__mockSim.speed);
    expect(got).toBeCloseTo(speed, 1);
    await expect(page.getByTestId('sim-time')).toContainText(text);
    await page.screenshot({ path: `shots/sim-speed-${name}.png`, clip: { x: 0, y: 0, width: 1280, height: 120 } });
  }
  // Simulated time advances ~10x faster at 10x than at 1x.
  await setSpeed(page, 667);
  const t0 = await page.evaluate(() => (window as unknown as W).__mockSim.simSeconds);
  await page.waitForTimeout(600);
  const t1 = await page.evaluate(() => (window as unknown as W).__mockSim.simSeconds);
  await setSpeed(page, 1000);
  await page.waitForTimeout(150);
  const u0 = await page.evaluate(() => (window as unknown as W).__mockSim.simSeconds);
  await page.waitForTimeout(600);
  const u1 = await page.evaluate(() => (window as unknown as W).__mockSim.simSeconds);
  expect((u1 - u0) / (t1 - t0)).toBeGreaterThan(5);
});

test('pushbutton is momentary while running', async ({ page }) => {
  await open(page);
  await loadBlink(page);
  const id = await page.evaluate(async () => {
    const s = (window as any).__pinboard;
    const p = await s.addPart('pushbutton', 0, 'e30', 0);
    return p?.id as string;
  });
  expect(id).toBeTruthy();
  await page.getByRole('button', { name: 'Run', exact: true }).click();
  await page.getByRole('button', { name: 'Fit to view' }).click();
  await page.waitForTimeout(300);
  const mm: [number, number] = await page.evaluate((pid) => {
    const s = (window as any).__pinboard;
    return s.geom(s.partById(pid)).centre;
  }, id);
  const c = page.getByTestId('canvas');
  const box = (await c.boundingBox())!;
  const k = Number(await c.getAttribute('data-zoom'));
  const [px, py] = [box.x + Number(await c.getAttribute('data-vx')) + mm[0] * k, box.y + Number(await c.getAttribute('data-vy')) + mm[1] * k];
  await page.mouse.move(px, py);
  await page.mouse.down();
  await expect(page.locator(`[data-part="${id}"]`)).toHaveAttribute('data-pressed', 'true');
  expect(await page.evaluate((pid) => (window as unknown as W).__mockSim.isPressed(pid), id)).toBe(true);
  await page.mouse.up();
  await expect(page.locator(`[data-part="${id}"]`)).toHaveAttribute('data-pressed', 'false');
  expect(await page.evaluate((pid) => (window as unknown as W).__mockSim.isPressed(pid), id)).toBe(false);
});

test('serial hello prints in the Serial Monitor and follows run state', async ({ page }) => {
  await open(page, 'dark');
  await page.getByTestId('menu-button').click();
  await page.getByText('Templates').first().hover();
  await page.getByTestId('menu-template-serial_hello').click();
  await expect(page.getByTestId('toast').first()).toContainText('Loaded Serial hello - press Run');
  await page.getByRole('button', { name: 'Run', exact: true }).click();
  await page.getByRole('button', { name: 'Stop' }).waitFor();
  await page.getByRole('tab', { name: 'Program' }).click();
  await page.getByTestId('program-mode').waitFor();
  await page.getByRole('tab', { name: 'Serial Monitor' }).click();
  await page.waitForFunction(() => (window as any).__mockSim.simSeconds > 2.2, null, { timeout: 8000 }).catch(() => {});
  await expect(page.getByTestId('serial-monitor')).toContainText('Hello from Pinboard');
  await page.screenshot({ path: 'shots/sim-serial.png' });
  await page.getByRole('tab', { name: 'Build' }).click();
  await page.getByRole('button', { name: 'Stop' }).click();
  await page.getByRole('tab', { name: 'Program' }).click();
  await page.getByRole('tab', { name: 'Serial Monitor' }).click();
  await expect(page.getByTestId('serial-status')).toBeVisible(); // disconnected after Stop
});
