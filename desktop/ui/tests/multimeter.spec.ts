import { expect, test, type Page } from '@playwright/test';

// Browser mode: the mock sim feeds `probe_voltages` for the nodes the UI requested. The real engine
// path (UI node JSON -> engine -> voltages) is covered by sim_cmds.rs `probe_voltages_follow_the_blink_circuit`.
const BASE = process.env.PB_BASE ?? `http://localhost:${process.env.PB_PORT ?? '4173'}`;
type Pt = [number, number];
type W = { __mockSim: { probeVolts: Record<string, number | null>; probeCalls: string[][]; loaded: boolean } };

const key = (n: unknown) => JSON.stringify(n);
const holeKey = (bb: number, col: string, row: number) => key({ Hole: { breadboard: bb, hole: { Strip: { col, row } } } });
const A11 = holeKey(0, 'a', 11); // LED cathode / resistor top (Blink template: D13 - a10, LED b10-b11, R c11-c15, GND - a15)
const A15 = holeKey(0, 'a', 15);
const A10 = holeKey(0, 'a', 10);

async function open(page: Page, theme = 'light', template = true) {
  await page.addInitScript((t) => localStorage.setItem('pinboard.theme', t), theme);
  await page.goto(BASE);
  await page.getByTestId('board-uno').click();
  await page.getByTestId('board-art').waitFor();
  await page.waitForFunction(() => (window as any).__pinboard?.ready && (window as any).__pinboard.boardPins.length > 0);
  await page.waitForTimeout(300);
  if (template) {
    await page.getByTestId('menu-button').click();
    await page.getByText('Templates').first().hover();
    await page.getByTestId('menu-template-blink_classic').click();
    await expect(page.getByTestId('toast').first()).toContainText('Loaded Blink - press Run');
    await page.waitForFunction(() => (window as any).__pinboard.parts.length === 2);
    await page.waitForTimeout(400);
  }
  await page.getByRole('button', { name: 'Fit to view' }).click();
}
const run = <T>(page: Page, expr: string): Promise<T> => page.evaluate((e) => new Function('s', `return ${e}`)((window as any).__pinboard), expr);
const volts = (page: Page, v: Record<string, number | null>) => page.evaluate((x) => Object.assign((window as unknown as W).__mockSim.probeVolts, x), v);
const calls = (page: Page) => page.evaluate(() => (window as unknown as W).__mockSim.probeCalls);

async function view(page: Page) {
  const c = page.getByTestId('canvas');
  const box = (await c.boundingBox())!;
  return { box, k: Number(await c.getAttribute('data-zoom')), vx: Number(await c.getAttribute('data-vx')), vy: Number(await c.getAttribute('data-vy')) };
}
async function screen(page: Page, mm: Pt) {
  const v = await view(page);
  return { x: v.box.x + v.vx + mm[0] * v.k, y: v.box.y + v.vy + mm[1] * v.k };
}
const holeAt = async (page: Page, hole: string) => screen(page, (await run<Pt>(page, `s.holeMm(0, '${hole}')`))!);
const pinAt = async (page: Page, name: string) => screen(page, (await run<Pt>(page, `s.boardPinMm('${name}')`))!);
const centre = async (page: Page, id: string) => {
  const b = (await page.getByTestId(id).boundingBox())!;
  return { x: b.x + b.width / 2, y: b.y + b.height / 2 };
};
/** Real pointer drag: press on `from`, move through a midpoint, release on `to`. */
async function drag(page: Page, from: { x: number; y: number }, to: { x: number; y: number }) {
  await page.mouse.move(from.x, from.y);
  await page.mouse.down();
  await page.mouse.move((from.x + to.x) / 2, (from.y + to.y) / 2, { steps: 4 });
  await page.mouse.move(to.x, to.y, { steps: 4 });
  await page.mouse.up();
}
const readout = (page: Page) => page.getByTestId('mm-readout');
const value = async (page: Page) =>
  `${await page.getByTestId('mm-sign').textContent()}${await page.getByTestId('mm-value').textContent()} ${await page.getByTestId('mm-unit').textContent()}`.trim();

async function openMeter(page: Page) {
  await page.getByTestId('instrument-multimeter').click();
  await expect(page.getByTestId('instrument-flyout')).toBeVisible();
  // Zoom in on the circuit so its holes clear the flyout: pan the board right of the panel.
  const f = (await page.getByTestId('instrument-flyout').boundingBox())!;
  const c = (await page.getByTestId('canvas').boundingBox())!;
  void f;
  void c;
}
/** Both probes on the Blink circuit: + on a11, - on a15. */
async function placeBoth(page: Page) {
  await drag(page, await centre(page, 'chip-plus'), await holeAt(page, 'a11'));
  await expect(page.getByTestId('probe-plus')).toBeVisible();
  await drag(page, await centre(page, 'chip-minus'), await holeAt(page, 'a15'));
  await expect(page.getByTestId('probe-minus')).toBeVisible();
}
/** The flyout (docked on the right) must not cover the holes used below (a drop on the flyout removes a probe). */
async function clearOfFlyout(page: Page, withBoardPin = false) {
  const f = (await page.getByTestId('instrument-flyout').boundingBox())!;
  const pts = [await holeAt(page, 'a10'), await holeAt(page, 'a11'), await holeAt(page, 'a15')];
  if (withBoardPin) pts.push(await pinAt(page, 'D13'));
  const maxX = Math.max(...pts.map((p) => p.x));
  if (maxX > f.x - 24) {
    // pan the canvas left by dragging empty space
    const c = (await page.getByTestId('canvas').boundingBox())!;
    const dx = maxX - (f.x - 60);
    const y = c.y + c.height - 40;
    await drag(page, { x: c.x + 300, y }, { x: c.x + 300 - dx, y });
  }
}

test('rail: toggle by click and keyboard, one flyout, Esc closes and returns focus', async ({ page }) => {
  await open(page);
  const rail = page.getByTestId('instrument-rail');
  await expect(rail).toBeVisible();
  const btn = page.getByTestId('instrument-multimeter');
  await expect(btn).toHaveAttribute('aria-label', 'Multimeter');
  await expect(btn).toHaveAttribute('aria-pressed', 'false');
  const vw = page.viewportSize()!.width;
  const rb = (await rail.boundingBox())!;
  expect(rb.x + rb.width).toBeGreaterThan(vw - 2); // far right edge
  expect(rb.x + rb.width).toBeLessThanOrEqual(vw + 0.5);
  expect(rb.width).toBeLessThanOrEqual(42);
  // The canvas ends where the rail begins; the rail is the last focusable column (Tab order = visual order).
  const cb = (await page.getByTestId('canvas').boundingBox())!;
  expect(Math.abs(cb.x + cb.width - rb.x)).toBeLessThan(1.5);
  await expect(page.getByTestId('instrument-flyout')).toHaveCount(0);
  await btn.click();
  await expect(page.getByTestId('instrument-flyout')).toBeVisible();
  await expect(btn).toHaveAttribute('aria-pressed', 'true');
  // The fold-out opens to the LEFT of the rail: its right edge sits at the rail's left edge (within the 8 px gutter).
  const fb = (await page.getByTestId('instrument-flyout').boundingBox())!;
  expect(fb.x + fb.width).toBeLessThanOrEqual(rb.x + 0.5);
  expect(rb.x - (fb.x + fb.width)).toBeLessThanOrEqual(9);
  expect(fb.y).toBeGreaterThanOrEqual(cb.y);
  await btn.click();
  await expect(page.getByTestId('instrument-flyout')).toHaveCount(0);
  // Keyboard: focus the rail button, Enter opens, Esc closes and keeps the focus on the button.
  await btn.focus();
  await page.keyboard.press('Enter');
  await expect(page.getByTestId('instrument-flyout')).toBeVisible();
  await page.getByTestId('instrument-close').focus();
  await page.keyboard.press('Escape');
  await expect(page.getByTestId('instrument-flyout')).toHaveCount(0);
  await expect(btn).toBeFocused();
  // The rail comes after the canvas in DOM order, so Tab order follows the visual order.
  expect(await rail.evaluate((r) => !!(document.querySelector('[data-testid="canvas"]')!.compareDocumentPosition(r) & Node.DOCUMENT_POSITION_FOLLOWING))).toBe(true);
  // Tab reaches the rail button from the page start.
  await page.locator('body').click({ position: { x: 700, y: 3 } });
  let reached = false;
  for (let i = 0; i < 200 && !reached; i++) {
    await page.keyboard.press('Tab');
    reached = await btn.evaluate((e) => e === document.activeElement);
  }
  expect(reached).toBe(true);
});

test('drag both probes from the panel onto the circuit and read the resistor voltage', async ({ page }) => {
  await open(page);
  await openMeter(page);
  await clearOfFlyout(page);
  await expect(readout(page)).toHaveAttribute('data-state', 'prompt');
  await expect(page.getByTestId('mm-value')).toHaveText('— —');
  await expect(page.getByTestId('mm-note')).toHaveText('Place both probes');
  await expect(page.getByTestId('probe-layer')).toBeAttached();

  await drag(page, await centre(page, 'chip-plus'), await holeAt(page, 'a11'));
  await expect(page.getByTestId('probe-plus')).toHaveAttribute('data-node', 'Hole a11');
  await expect(readout(page)).toHaveAttribute('data-state', 'prompt'); // one probe is not enough
  expect(await calls(page).then((c) => c.at(-1))).toEqual([A11]);

  await drag(page, await centre(page, 'chip-minus'), await holeAt(page, 'a15'));
  await expect(page.getByTestId('probe-minus')).toHaveAttribute('data-node', 'Hole a15');
  expect(await calls(page).then((c) => c.at(-1))).toEqual([A11, A15]);
  await volts(page, { [A11]: 3.3, [A15]: 0 });
  await expect.poll(() => value(page)).toBe('3.300 V');
  await expect(page.getByTestId('mm-note')).toHaveText('Hole a11 − Hole a15');
  await expect(page.getByTestId('chip-plus-node')).toHaveText('Hole a11');

  // A reading below 1 V is shown in mV; reversing the sign shows a minus.
  await volts(page, { [A11]: 0.4995, [A15]: 0 });
  await expect.poll(() => value(page)).toBe('499.5 mV');
  await volts(page, { [A11]: 0, [A15]: 3.3 });
  await expect.poll(() => value(page)).toBe('−3.300 V');
  // Floating net.
  await volts(page, { [A11]: null });
  await expect(readout(page)).toHaveAttribute('data-state', 'open');
  await expect(page.getByTestId('mm-value')).toHaveText('open');
});

test('probes snap to board pins, move by dragging, and drag back onto the panel removes them', async ({ page }) => {
  await open(page);
  await openMeter(page);
  await clearOfFlyout(page, true);
  await placeBoth(page);
  // Drag the red marker from a11 to the D13 header pin: it snaps to that pin.
  const d13 = await pinAt(page, 'D13');
  const fb = (await page.getByTestId('instrument-flyout').boundingBox())!;
  expect(d13.x).toBeLessThan(fb.x); // the flyout is docked on the right
  const tip = await holeAt(page, 'a11');
  await drag(page, { x: tip.x, y: tip.y }, { x: d13.x + 3, y: d13.y + 2 });
  await expect(page.getByTestId('probe-plus')).toHaveAttribute('data-node', 'D13');
  const last = (await calls(page)).at(-1)!;
  expect(last).toContain(key({ BoardPin: 'D13' }));
  await volts(page, { [key({ BoardPin: 'D13' })]: 5, [A15]: 0 });
  await expect.poll(() => value(page)).toBe('5.000 V');
  // Dropping on empty canvas leaves the probe where it was.
  const c = (await page.getByTestId('canvas').boundingBox())!;
  const at = await pinAt(page, 'D13');
  await drag(page, at, { x: c.x + 80, y: c.y + 60 });
  await expect(page.getByTestId('probe-plus')).toHaveAttribute('data-node', 'D13');
  // Drag the marker back onto the panel: removed, reading returns to the prompt.
  await drag(page, await pinAt(page, 'D13'), await centre(page, 'mm-readout'));
  await expect(page.getByTestId('probe-plus')).toHaveCount(0);
  await expect(readout(page)).toHaveAttribute('data-state', 'prompt');
  await expect(page.getByTestId('chip-plus-node')).toHaveText('In tray');
  // The remove button and Clear do the same.
  await drag(page, await centre(page, 'chip-plus'), await holeAt(page, 'a10'));
  await expect(page.getByTestId('probe-plus')).toBeVisible();
  await page.getByTestId('remove-plus').click();
  await expect(page.getByTestId('probe-plus')).toHaveCount(0);
  await page.getByTestId('mm-clear').click();
  await expect(page.getByTestId('probe-minus')).toHaveCount(0);
  expect((await calls(page)).at(-1)).toEqual([]);
});

test('closing the fold-out removes the probes and stops asking the engine; reopening restores them', async ({ page }) => {
  await open(page);
  await openMeter(page);
  await clearOfFlyout(page);
  await placeBoth(page);
  await volts(page, { [A11]: 3.3, [A15]: 0 });
  await expect.poll(() => value(page)).toBe('3.300 V');
  const n = (await calls(page)).length;
  await page.getByTestId('instrument-multimeter').click();
  await expect(page.getByTestId('instrument-flyout')).toHaveCount(0);
  await expect(page.getByTestId('probe-plus')).toHaveCount(0);
  await expect(page.getByTestId('probe-layer')).toHaveCount(0);
  await expect.poll(async () => (await calls(page)).at(-1)).toEqual([]); // sim_probe_set with an empty list
  const closed = (await calls(page)).length;
  expect(closed).toBe(n + 1);
  // The engine reports nothing while closed.
  expect(await page.evaluate(() => (window as any).__mockSim.snapshot().probe_voltages)).toEqual({});
  await page.waitForTimeout(300);
  expect((await calls(page)).length).toBe(closed); // no further requests
  // Reopen: the last positions are restored and requested again.
  await page.getByTestId('instrument-multimeter').click();
  await expect(page.getByTestId('probe-plus')).toHaveAttribute('data-node', 'Hole a11');
  await expect(page.getByTestId('probe-minus')).toHaveAttribute('data-node', 'Hole a15');
  expect((await calls(page)).at(-1)).toEqual([A11, A15]);
  await expect.poll(() => value(page)).toBe('3.300 V');
});

test('probes stay attached to their node when the breadboard moves', async ({ page }) => {
  await open(page);
  await openMeter(page);
  await clearOfFlyout(page);
  await placeBoth(page);
  const before = await centre(page, 'probe-plus');
  const bb = await run<{ x: number; y: number }>(page, 's.bbs[0]');
  expect(await run<boolean>(page, `s.poseBB(0, ${bb.x}, ${bb.y + 4})`)).toBe(true);
  await page.waitForTimeout(100);
  const after = await centre(page, 'probe-plus');
  expect(after.x).toBeCloseTo(before.x, 0);
  expect(after.y - before.y).toBeGreaterThan(5); // moved with the board (4 cells down)
  const tip = await holeAt(page, 'a11');
  await expect(page.getByTestId('probe-plus')).toHaveAttribute('transform', new RegExp(`translate\\(${(await run<Pt>(page, "s.holeMm(0,'a11')"))![0]}`));
  void tip;
});

test('without a simulation the readout shows a dash; reads are steady (no layout shift)', async ({ page }) => {
  await open(page, 'light', false);
  await page.getByTestId('instrument-multimeter').click();
  const a = await pinAt(page, '5V');
  const g = await pinAt(page, 'GND');
  await drag(page, await centre(page, 'chip-plus'), a);
  await drag(page, await centre(page, 'chip-minus'), g);
  await expect(page.getByTestId('probe-minus')).toBeVisible();
  await expect(readout(page)).toHaveAttribute('data-state', 'wait');
  await expect(page.getByTestId('mm-value')).toHaveText('—');
  await expect(page.getByTestId('mm-note')).toHaveText('No simulation loaded');
  // Layout stays put across very different readings.
  await page.evaluate(() => ((window as unknown as W).__mockSim.loaded = true));
  const k5 = key({ BoardPin: '5V' });
  const kg = key({ BoardPin: 'GND' });
  const box = async () => (await readout(page).boundingBox())!;
  const widths = new Set<number>();
  for (const v of [5, 0.0123, -3.3, 12.5, 0, 0.0005]) {
    await volts(page, { [k5]: v, [kg]: 0 });
    await page.waitForTimeout(120);
    const b = await box();
    widths.add(Math.round(b.width));
    expect(Math.round(b.height)).toBe(Math.round((await box()).height));
  }
  expect(widths.size).toBe(1);
});

for (const theme of ['light', 'dark']) {
  for (const [w, h] of [[1440, 900], [1100, 700], [900, 600]] as const) {
    test(`screenshots (${theme}, ${w}x${h}): rail, open multimeter with both probes on the running circuit, zoom control and a toast`, async ({ page }) => {
      await page.setViewportSize({ width: w, height: h });
      await open(page, theme);
      await page.mouse.move(5, h - 10);
      await page.screenshot({ path: `shots/multimeter-rail-${theme}-${w}x${h}.png` });
      await openMeter(page);
      await clearOfFlyout(page);
      await page.getByRole('button', { name: 'Run', exact: true }).click();
      await placeBoth(page);
      await volts(page, { [A10]: 5, [A11]: 3.3, [A15]: 0 });
      await expect.poll(() => value(page)).toBe('3.300 V');
      await run(page, `s.toast('Layout check: the toast stays clear of the fold-out', 'info', 60000)`);
      await expect(page.getByTestId('toast').first()).toBeVisible();
      await page.mouse.move(5, h - 10);
      await page.screenshot({ path: `shots/multimeter-open-${theme}-${w}x${h}.png` });
    });
  }
}
