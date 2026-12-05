import { expect, test, type Page } from '@playwright/test';

// Browser mode: the mock sim serves synthetic traces (`__mockSim.traceWave`) through the same
// `simTraceSet` / `simTracePull` calls the Tauri build makes. The engine side (edges, period, PWM
// duty, the JSON round trip) is covered by the Rust tests in engine/src/emulator/trace_tests.rs and
// desktop/src-tauri/src/sim_cmds.rs `trace_round_trip_with_ui_json`.
const BASE = process.env.PB_BASE ?? `http://localhost:${process.env.PB_PORT ?? '4173'}`;
type Pt = [number, number];
type Wave = Record<string, unknown>;
type Mock = {
  traceWave: Record<string, Wave | undefined>;
  traceCalls: string[][];
  tracePulls: number;
  traces: { key: string; node: unknown }[];
  simSeconds: number;
  seek: (s: number) => void;
  loadHex: (p: string) => void;
};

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
const mock = <T>(page: Page, fn: (m: Mock) => T): Promise<T> => page.evaluate(`(${fn.toString()})(window.__mockSim)`) as Promise<T>;
const setWave = (page: Page, key: string, w: Wave) => page.evaluate(([k, x]) => ((window as any).__mockSim.traceWave[k as string] = x), [key, w] as const);

async function view(page: Page) {
  const c = page.getByTestId('canvas');
  const box = (await c.boundingBox())!;
  return { box, k: Number(await c.getAttribute('data-zoom')), vx: Number(await c.getAttribute('data-vx')), vy: Number(await c.getAttribute('data-vy')) };
}
async function screen(page: Page, mm: Pt) {
  const v = await view(page);
  return { x: v.box.x + v.vx + mm[0] * v.k, y: v.box.y + v.vy + mm[1] * v.k };
}
const pinAt = async (page: Page, name: string) => screen(page, (await run<Pt>(page, `s.boardPinMm('${name}')`))!);
const centre = async (page: Page, id: string) => {
  const b = (await page.getByTestId(id).boundingBox())!;
  return { x: b.x + b.width / 2, y: b.y + b.height / 2 };
};
async function drag(page: Page, from: { x: number; y: number }, to: { x: number; y: number }) {
  await page.mouse.move(from.x, from.y);
  await page.mouse.down();
  await page.mouse.move((from.x + to.x) / 2, (from.y + to.y) / 2, { steps: 4 });
  await page.mouse.move(to.x, to.y, { steps: 4 });
  await page.mouse.up();
}
/** Pan the canvas so every named pin sits left of the (wide) flyout, which is docked on the right. */
async function clearOfFlyout(page: Page, pins: string[]) {
  const f = (await page.getByTestId('instrument-flyout').boundingBox())!;
  const pts = await Promise.all(pins.map((p) => pinAt(page, p)));
  const maxX = Math.max(...pts.map((p) => p.x));
  if (maxX > f.x - 30) {
    const c = (await page.getByTestId('canvas').boundingBox())!;
    const dx = maxX - (f.x - 60);
    const y = c.y + c.height - 40;
    await drag(page, { x: c.x + 300, y }, { x: c.x + 300 - dx, y });
  }
}
async function openScope(page: Page) {
  await page.getByTestId('instrument-oscilloscope').click();
  await expect(page.getByTestId('oscilloscope')).toBeVisible();
}
const pick = (page: Page, id: string, value: string) => page.getByTestId(id).selectOption(value);

// ---- canvas pixel sampling (the screen is 340 x 220 CSS px) ----
type RGB = [number, number, number];
const CH1: RGB = [0xf2, 0xc9, 0x4c];
const CH2: RGB = [0x4d, 0xd0, 0xe1];
/** For every CSS column x of the screen: does a pixel within `rows` (CSS y range) look like `rgb`? */
async function scanColumns(page: Page, y0: number, y1: number, rgb: RGB, tol = 60): Promise<boolean[]> {
  return page.evaluate(
    ([a, b, c, t]) => {
      const cv = document.querySelector('[data-testid="scope-screen"]') as HTMLCanvasElement;
      const k = cv.width / 340;
      const d = cv.getContext('2d')!.getImageData(0, Math.floor((a as number) * k), cv.width, Math.max(1, Math.ceil(((b as number) - (a as number)) * k))).data;
      const w = cv.width;
      const rows = d.length / 4 / w;
      const out: boolean[] = [];
      for (let x = 0; x < 340; x++) {
        let hit = false;
        for (let r = 0; r < rows && !hit; r++) {
          for (let dx = 0; dx < k && !hit; dx++) {
            const i = (r * w + Math.floor(x * k) + dx) * 4;
            const [R, G, B] = c as number[];
            hit = Math.abs(d[i] - R) + Math.abs(d[i + 1] - G) + Math.abs(d[i + 2] - B) < (t as number);
          }
        }
        out.push(hit);
      }
      return out;
    },
    [y0, y1, rgb, tol] as const,
  );
}
/** CSS y of `volts` on the screen for a channel at `vdiv` and `pos`. */
const yOf = (v: number, vdiv = 1, pos = -3) => 110 - (v / vdiv + pos) * 27.5;
const share = (cols: boolean[], a = 0, b = 340) => cols.slice(a, b).filter(Boolean).length / (b - a);
const allWhere = (cols: boolean[], from: number, to: number) => cols.slice(from, to).every(Boolean);
const noneWhere = (cols: boolean[], from: number, to: number) => cols.slice(from, to).every((c) => !c);
const SQ100 = { kind: 'square', freq: 100, duty: 0.5 };

/** Scope open, CH1 tip dragged to D13 with a real mouse, a paused sim at 0.3 s, 100 Hz square on CH1. */
/** Number of separate high runs among columns lo..hi. */
function runs(cols: boolean[], lo: number, hi: number): number {
  let n = 0;
  for (let i = lo; i <= hi && i < cols.length; i++) if (cols[i] && !(i > lo && cols[i - 1])) n++;
  return n;
}

async function ready(page: Page, theme = 'light', wave: Wave | null = SQ100) {
  await open(page, theme);
  await openScope(page);
  await clearOfFlyout(page, ['D13']);
  if (wave) await setWave(page, 'ch1', wave);
  await mock(page, (m) => m.seek(0.3));
  await drag(page, await centre(page, 'scope-chip-1'), await pinAt(page, 'D13'));
  await expect(page.getByTestId('probe-ch1')).toHaveAttribute('data-node', 'D13');
  await expect(page.getByTestId('scope-status')).not.toHaveText('No signal');
}

test('rail button, tooltip and aria; Esc / X / rail close and return focus; footer states sim time', async ({ page }) => {
  await open(page);
  const btn = page.getByTestId('instrument-oscilloscope');
  await expect(btn).toHaveAttribute('aria-label', 'Oscilloscope');
  await expect(btn).toHaveAttribute('title', 'Oscilloscope');
  await expect(btn).toHaveAttribute('aria-pressed', 'false');
  await btn.click();
  await expect(page.getByTestId('instrument-flyout')).toBeVisible();
  await expect(btn).toHaveAttribute('aria-pressed', 'true');
  await expect(page.getByTestId('scope-ref')).toHaveText('ref: GND');
  expect(await page.getByTestId('scope-foot').getAttribute('title')).toContain('simulation time');
  const cv = (await page.getByTestId('scope-screen').boundingBox())!;
  expect(Math.round(cv.width)).toBe(340);
  expect(Math.round(cv.height)).toBe(220);
  // The canvas is backed at device resolution (retina).
  expect(await page.evaluate(() => (document.querySelector('[data-testid="scope-screen"]') as HTMLCanvasElement).width)).toBe(680);
  // Multimeter closes when the scope opens (one at a time).
  await page.getByTestId('instrument-multimeter').click();
  await expect(page.getByTestId('multimeter')).toBeVisible();
  await expect(page.getByTestId('oscilloscope')).toHaveCount(0);
  await btn.click();
  await page.getByTestId('instrument-close').focus();
  await page.keyboard.press('Escape');
  await expect(page.getByTestId('instrument-flyout')).toHaveCount(0);
  await expect(btn).toBeFocused();
  await btn.click();
  await page.getByTestId('instrument-close').click();
  await expect(page.getByTestId('instrument-flyout')).toHaveCount(0);
  await btn.click();
  await btn.click();
  await expect(page.getByTestId('instrument-flyout')).toHaveCount(0);
});

test('nothing is acquired until the fold-out is open AND an enabled channel has a placed tip', async ({ page }) => {
  await open(page);
  await openScope(page);
  await expect(page.getByTestId('scope-status')).toHaveText('No signal');
  await page.waitForTimeout(400);
  expect(await mock(page, (m) => m.tracePulls)).toBe(0);
  expect((await mock(page, (m) => m.traceCalls)).filter((c) => c.length)).toEqual([]);
  // Both enabled channels without a tip say so on the screen: their notes use the channel colours.
  const note1 = await scanColumns(page, 6, 20, CH1, 120);
  const note2 = await scanColumns(page, 21, 35, CH2, 120);
  expect(note1.some(Boolean) && note2.some(Boolean)).toBe(true);
  await clearOfFlyout(page, ['D13']);
  await drag(page, await centre(page, 'scope-chip-1'), await pinAt(page, 'D13'));
  await expect.poll(async () => (await mock(page, (m) => m.traceCalls)).at(-1)).toEqual(['ch1']);
  await expect.poll(() => mock(page, (m) => m.tracePulls)).toBeGreaterThan(0);
  // Disabling the only wired channel switches acquisition off again.
  await page.getByTestId('scope-en-1').click();
  await expect.poll(async () => (await mock(page, (m) => m.traceCalls)).at(-1)).toEqual([]);
  const n = await mock(page, (m) => m.tracePulls);
  await page.waitForTimeout(300);
  expect(await mock(page, (m) => m.tracePulls)).toBe(n);
});

test('drag CH1 to D13 with a real mouse: a 100 Hz square wave of 50% duty fills the right columns', async ({ page }) => {
  await ready(page);
  // 5 ms/div, 1 V/div, CH1 at pos -3: 5 V sits 2 divisions above the centre.
  await expect(page.getByTestId('scope-timediv')).toHaveValue('0.005');
  await expect(page.getByTestId('scope-status')).toHaveText("Trig'd");
  await expect.poll(async () => share(await scanColumns(page, yOf(5) - 1.5, yOf(5) + 1.5, CH1))).toBeGreaterThan(0.4);
  const hi = await scanColumns(page, yOf(5) - 1.5, yOf(5) + 1.5, CH1);
  const lo = await scanColumns(page, yOf(0) - 1.5, yOf(0) + 1.5, CH1);
  // The trigger point is one division (34 px) in; the wave is high for 1 division (34 px), low for the next.
  expect(allWhere(hi, 38, 64)).toBe(true);
  expect(noneWhere(hi, 72, 98)).toBe(true);
  expect(allWhere(hi, 106, 132)).toBe(true);
  expect(allWhere(lo, 72, 98)).toBe(true);
  expect(noneWhere(lo, 40, 62)).toBe(true);
  expect(share(hi)).toBeGreaterThan(0.44);
  expect(share(hi)).toBeLessThan(0.56);
  // Measurements of the triggered channel.
  await expect(page.getByTestId('scope-vpp')).toHaveText('5.00 V');
  await expect(page.getByTestId('scope-vmax')).toHaveText('5.00 V');
  await expect(page.getByTestId('scope-vmin')).toHaveText('0.00 V');
  await expect(page.getByTestId('scope-freq')).toHaveText('100 Hz');
  await expect(page.getByTestId('scope-duty')).toHaveText('50 %');
  // CH2 is enabled but has no tip: nothing of it is drawn.
  expect(share(await scanColumns(page, 40, 220, CH2, 40))).toBeLessThan(0.02); // below the text notes
});

test('changing time/div rescales the waveform', async ({ page }) => {
  await ready(page);
  await pick(page, 'scope-timediv', '0.002'); // 2 ms/div: the 5 ms high phase is 85 px wide
  await expect.poll(async () => allWhere(await scanColumns(page, yOf(5) - 1.5, yOf(5) + 1.5, CH1), 40, 115)).toBe(true);
  const hi = await scanColumns(page, yOf(5) - 1.5, yOf(5) + 1.5, CH1);
  expect(noneWhere(hi, 125, 200)).toBe(true);
  await expect(page.getByTestId('scope-freq')).toHaveText('100 Hz');
  const hiRuns = async () => runs(await scanColumns(page, yOf(5) - 1.5, yOf(5) + 1.5, CH1), 30, 340);
  expect(await hiRuns()).toBeLessThanOrEqual(4); // 2 ms/div: about 2 high runs in the window
  await pick(page, 'scope-timediv', '0.02'); // 20 ms/div: the 5 ms high phase is 8.5 px, about 18 runs
  await expect.poll(hiRuns).toBeGreaterThanOrEqual(12);
  // volts/div and position move the trace vertically
  await pick(page, 'scope-vdiv-1', '2');
  await expect.poll(async () => share(await scanColumns(page, yOf(5, 2) - 1.5, yOf(5, 2) + 1.5, CH1))).toBeGreaterThan(0.3);
});

test('dragging the trigger level marker moves the trigger point', async ({ page }) => {
  // Stairs: 0 V, 2 V at 2 ms, 5 V at 4 ms, back to 0 V at 7 ms, every 10 ms.
  await ready(page, 'light', { kind: 'steps', period: 0.01, steps: [[0, 0], [0.002, 2], [0.004, 5], [0.007, 0]] });
  await pick(page, 'scope-timediv', '0.001'); // span 10 ms: the trigger point is at 34 px
  const first5 = async () => (await scanColumns(page, yOf(5) - 1.5, yOf(5) + 1.5, CH1)).findIndex(Boolean);
  // Level 2.5 V rising: the 2 V -> 5 V step triggers, so the 5 V level starts at the trigger point.
  await expect.poll(first5).toBeGreaterThan(30);
  expect(await first5()).toBeLessThan(40);
  // Drag the marker below 2 V: the first step now triggers, 2 ms (68 px at 1 ms/div... 34 px/div) earlier than the 5 V step.
  const marker = await centre(page, 'scope-trig-marker');
  const cv = (await page.getByTestId('scope-screen').boundingBox())!;
  await drag(page, marker, { x: marker.x, y: cv.y + yOf(1) });
  await expect.poll(async () => Number(await page.getByTestId('scope-trig-level').inputValue())).toBeCloseTo(1, 0);
  await expect.poll(first5).toBeGreaterThan(95); // 5 V now begins two divisions after the trigger point
  expect(await first5()).toBeLessThan(110);
  // The numeric field does the same.
  await page.getByTestId('scope-trig-level').fill('4');
  await page.getByTestId('scope-trig-level').press('Enter');
  await expect.poll(first5).toBeLessThan(40);
  // Falling edge on the same wave triggers at the 7 ms step.
  await pick(page, 'scope-trig-edge', 'falling');
  await expect(page.getByTestId('scope-status')).toHaveText("Trig'd");
});

test('Stop freezes the screen; Run resumes; closing sends the stop command and clears the probes', async ({ page }) => {
  await ready(page, 'light', { kind: 'square', freq: 1, duty: 0.5 });
  await pick(page, 'scope-timediv', '0.2'); // 200 ms/div: the 2 s window
  await page.getByRole('button', { name: 'Run', exact: true }).click(); // simulation runs: time advances
  await expect.poll(() => mock(page, (m) => m.simSeconds)).toBeGreaterThan(0.8);
  await expect.poll(() => mock(page, (m) => m.tracePulls)).toBeGreaterThan(3);
  await page.getByTestId('scope-run').click();
  await expect(page.getByTestId('scope-status')).toHaveText('Stop');
  const frozen = await page.evaluate(() => (document.querySelector('[data-testid="scope-screen"]') as HTMLCanvasElement).toDataURL());
  const pulls = await mock(page, (m) => m.tracePulls);
  await page.waitForTimeout(600);
  expect(await mock(page, (m) => m.tracePulls)).toBe(pulls);
  expect(await page.evaluate(() => (document.querySelector('[data-testid="scope-screen"]') as HTMLCanvasElement).toDataURL())).toBe(frozen);
  expect(await mock(page, (m) => m.simSeconds)).toBeGreaterThan(1.0); // the simulation itself kept going
  await page.getByTestId('scope-run').click();
  await expect.poll(() => mock(page, (m) => m.tracePulls)).toBeGreaterThan(pulls);
  // Close: engine told to stop tracing, markers hidden, no more pulls.
  await page.getByTestId('instrument-oscilloscope').click();
  await expect(page.getByTestId('probe-ch1')).toHaveCount(0);
  await expect(page.getByTestId('probe-layer')).toHaveCount(0);
  await expect.poll(async () => (await mock(page, (m) => m.traceCalls)).at(-1)).toEqual([]);
  const after = await mock(page, (m) => m.tracePulls);
  await page.waitForTimeout(300);
  expect(await mock(page, (m) => m.tracePulls)).toBe(after);
  // Reopen: tip restored and recording again.
  await page.getByTestId('instrument-oscilloscope').click();
  await expect(page.getByTestId('probe-ch1')).toHaveAttribute('data-node', 'D13');
  await expect.poll(async () => (await mock(page, (m) => m.traceCalls)).at(-1)).toEqual(['ch1']);
});

test('Single captures once and stops; a simulation reset clears the screen', async ({ page }) => {
  await ready(page, 'light', SQ100);
  await mock(page, (m) => ((m as any).running = true)); // time advances: edges after the arm time arrive
  await page.getByTestId('scope-mode-single').click();
  await expect.poll(async () => page.getByTestId('oscilloscope').getAttribute('data-run')).toBe('false'); // captured the first edge
  await expect(page.getByTestId('scope-status')).toHaveText('Stop');
  // Re-arm with the simulation paused: waits.
  await mock(page, (m) => ((m as any).running = false));
  await page.getByTestId('scope-arm').click();
  await expect(page.getByTestId('scope-status')).toHaveText('Armed');
  // Reset the simulation: epoch changes and the old picture is gone.
  await page.getByTestId('scope-mode-auto').click();
  await expect(page.getByTestId('scope-status')).not.toHaveText('Armed');
  await expect.poll(async () => share(await scanColumns(page, yOf(5) - 1.5, yOf(5) + 1.5, CH1))).toBeGreaterThan(0.3);
  await mock(page, (m) => m.loadHex('/x/blink_classic_uno.hex')); // reset to time 0: new epoch
  await mock(page, (m) => m.seek(0));
  await expect.poll(async () => share(await scanColumns(page, 0, 220, CH1, 25))).toBeLessThan(0.2);
  await page.getByTestId('scope-mode-auto').click();
});

test('900x600: the fold-out fits the canvas area and every control is reachable', async ({ page }) => {
  await page.setViewportSize({ width: 900, height: 600 });
  await open(page, 'light', false);
  await openScope(page);
  const fly = page.getByTestId('instrument-flyout');
  const canvas = (await page.getByTestId('canvas').boundingBox())!;
  const fb = (await fly.boundingBox())!;
  expect(fb.height).toBeLessThanOrEqual(canvas.height);
  expect(fb.y + fb.height).toBeLessThanOrEqual(canvas.y + canvas.height + 1);
  for (const id of ['instrument-close', 'scope-trig-src', 'scope-trig-edge', 'scope-trig-level', 'scope-mode-auto', 'scope-mode-normal', 'scope-mode-single', 'scope-run']) {
    const el = page.getByTestId(id);
    await el.scrollIntoViewIfNeeded();
    await expect(el).toBeVisible();
    const b = (await el.boundingBox())!;
    expect(b.y).toBeGreaterThanOrEqual(fb.y - 1);
    expect(b.y + b.height).toBeLessThanOrEqual(fb.y + fb.height + 1);
  }
  await page.getByTestId('scope-run').click(); // clickable, not covered
  await expect(page.getByTestId('oscilloscope')).toHaveAttribute('data-run', 'false');
  // The fold-out (docked right) must not cover the zoom control or the toast area, even with a toast showing.
  await page.evaluate(() => (window as any).__pinboard.toast('Layout check toast', 'info'));
  const toast = page.getByTestId('toast').first();
  await expect(toast).toBeVisible();
  const overlaps = (a: { x: number; y: number; width: number; height: number }, b: { x: number; y: number; width: number; height: number }) =>
    a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height;
  const fb2 = (await fly.boundingBox())!;
  const zb = (await page.getByTestId('zoom-level').boundingBox())!;
  const tb = (await toast.boundingBox())!;
  expect(overlaps(fb2, zb)).toBe(false);
  expect(overlaps(fb2, tb)).toBe(false);
  expect(zb.x + zb.width).toBeLessThanOrEqual(canvas.x + canvas.width); // zoom stays inside the canvas, left of the rail
  await page.getByTestId('zoom-level').getByRole('button', { name: 'Zoom in' }).click(); // reachable
  await page.mouse.move(5, 590);
  await page.screenshot({ path: 'shots/oscilloscope-900x600.png' });
});

test('1440x900: the whole scope fits without scrolling', async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await open(page, 'light', false);
  await openScope(page);
  const body = page.getByTestId('instrument-flyout').locator('.body');
  const m = await body.evaluate((el) => ({ sh: el.scrollHeight, ch: el.clientHeight }));
  expect(m.sh).toBeLessThanOrEqual(m.ch + 1);
});

for (const theme of ['light', 'dark']) {
  test(`screenshots (${theme}): Blink on D13 at 200 ms/div; PWM on D9 and D5`, async ({ page }) => {
    await page.setViewportSize({ width: 1280, height: 800 });
    await open(page, theme);
    await openScope(page);
    await clearOfFlyout(page, ['D13', 'D9', 'D5']);
    await mock(page, (m) => m.seek(3.4)); // Blink: D13 toggles every second
    await drag(page, await centre(page, 'scope-chip-1'), await pinAt(page, 'D13'));
    await expect(page.getByTestId('probe-ch1')).toBeVisible();
    await pick(page, 'scope-timediv', '0.2');
    await page.getByTestId('scope-trig-level').fill('2.5');
    await page.getByTestId('scope-trig-level').press('Enter');
    await page.waitForTimeout(250);
    await page.mouse.move(5, 790);
    await page.screenshot({ path: `shots/oscilloscope-blink-${theme}.png` });
    // PWM: millis_pwm drives D9 (490 Hz, 25%) and D5 (977 Hz, 50%).
    await mock(page, (m) => m.loadHex('/x/millis_pwm_uno.hex'));
    await mock(page, (m) => m.seek(0.3));
    await drag(page, await centre(page, 'scope-chip-2'), await pinAt(page, 'D9'));
    await drag(page, await pinAt(page, 'D13'), await pinAt(page, 'D5'));
    await pick(page, 'scope-timediv', '0.001');
    await pick(page, 'scope-vdiv-1', '2');
    await pick(page, 'scope-vdiv-2', '2');
    await page.getByTestId('scope-pos-2').fill('-0.5');
    await expect(page.getByTestId('scope-freq')).toHaveText('977 Hz');
    await page.mouse.move(5, 790);
    await page.screenshot({ path: `shots/oscilloscope-pwm-${theme}.png` });
  });
  for (const [w, h] of [[1440, 900], [1100, 700], [900, 600]] as const) {
    test(`screenshots (${theme}, ${w}x${h}): scope open with zoom control and a toast`, async ({ page }) => {
      await page.setViewportSize({ width: w, height: h });
      await open(page, theme);
      await openScope(page);
      await clearOfFlyout(page, ['D13']);
      await page.evaluate(() => (window as any).__pinboard.toast('Layout check: the toast stays clear of the fold-out', 'info', 60000));
      await expect(page.getByTestId('toast').first()).toBeVisible();
      await page.mouse.move(5, h - 10);
      await page.screenshot({ path: `shots/oscilloscope-layout-${theme}-${w}x${h}.png` });
    });
  }
}
