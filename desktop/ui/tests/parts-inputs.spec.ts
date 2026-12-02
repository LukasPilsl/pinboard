import { expect, test, type Page } from '@playwright/test';

// Input parts in browser mode (mock sim): dip-switch-8, tilt-switch, keypad-4x4, joystick.
// The mock sim records every `sim_set_part_input`, so the tests check the input names and values the
// UI sends, at zoom 0.5, 1 and 3 (px per mm).
const BASE = process.env.PB_BASE ?? `http://localhost:${process.env.PB_PORT ?? '4173'}`;
const ZOOMS = [0.5, 1, 3];
const ANCHORS = ['e30', 'f30', 'd30', 'g30', 'c30', 'h30', 'b30', 'i30'];
type P = [number, number];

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
  await page.getByTestId('menu-button').click();
  await page.getByText('Templates').first().hover();
  await page.getByTestId('menu-template-blink_classic').click();
  await page.waitForFunction(() => (window as any).__pinboard.parts.length === 2);
  await page.evaluate(() => {
    const s = (window as any).__pinboard;
    s.parts = [];
    s.wires = [];
    s.selection = null;
  });
}
const run = async (page: Page) => {
  await page.getByRole('button', { name: 'Run', exact: true }).click();
  await page.waitForFunction(() => (window as any).__mockSim.running);
};

async function place(page: Page, name: string, rot = 0) {
  const id = await page.evaluate(
    async ([n, r, anchors]) => {
      const s = (window as any).__pinboard;
      s.parts = [];
      for (const a of anchors as string[]) {
        const p = await s.addPart(n, 0, a, r);
        if (p) return p.id as string;
      }
      return null;
    },
    [name, rot, ANCHORS] as const,
  );
  expect(id, `${name} fits somewhere`).toBeTruthy();
  return id!;
}
const view = async (page: Page) => {
  const c = page.getByTestId('canvas');
  const b = (await c.boundingBox())!;
  return { ox: b.x + Number(await c.getAttribute('data-vx')), oy: b.y + Number(await c.getAttribute('data-vy')), k: Number(await c.getAttribute('data-zoom')) };
};
const toScreen = async (page: Page, mm: P): Promise<P> => {
  const v = await view(page);
  return [v.ox + mm[0] * v.k, v.oy + mm[1] * v.k];
};
async function zoomTo(page: Page, id: string, target: number) {
  await page.getByRole('button', { name: 'Fit to view' }).click();
  await page.waitForTimeout(150);
  const centre = await page.evaluate((pid) => {
    const s = (window as any).__pinboard;
    return s.geom(s.partById(pid)).centre as P;
  }, id);
  const at = await toScreen(page, centre);
  const zoom = async () => Number(await page.getByTestId('canvas').getAttribute('data-zoom'));
  await page.mouse.move(at[0], at[1]);
  for (let i = 0; i < 60 && Math.abs(Math.log((await zoom()) / target)) > 0.03; i++) {
    const f = Math.log(target / (await zoom()));
    await page.mouse.wheel(0, -Math.max(-400, Math.min(400, f / 0.0018)));
    await page.waitForTimeout(30);
  }
  await page.waitForTimeout(80);
}
/** Screen centre of an element of the part. */
async function centreOf(page: Page, id: string, testid: string, attr?: [string, string]): Promise<P> {
  const sel = `[data-part="${id}"] [data-testid="${testid}"]${attr ? `[${attr[0]}="${attr[1]}"]` : ''}`;
  const b = (await page.locator(sel).first().boundingBox())!;
  return [b.x + b.width / 2, b.y + b.height / 2];
}
const sent = (page: Page, id: string) => page.evaluate((pid) => ({ ...((window as any).__mockSim.inputs[pid] ?? {}) }) as Record<string, number>, id);
/** Names of the inputs currently at 1. */
const held = async (page: Page, id: string) => Object.entries(await sent(page, id)).filter(([, v]) => v === 1).map(([k]) => k).sort();
async function click(page: Page, p: P) {
  await page.mouse.move(p[0], p[1]);
  await page.mouse.down();
  await page.mouse.up();
}
/** Synthetic pointer (a second finger): the mouse is one pointer, keypad chords need several. */
const fire = (page: Page, id: string, key: string, type: 'pointerdown' | 'pointerup', pointerId: number) =>
  page.evaluate(
    ([pid, k, t, n]) => {
      const el = document.querySelector(`[data-part="${pid}"] [data-testid="keypad-hit"][data-key="${k}"]`)!;
      const r = el.getBoundingClientRect();
      el.dispatchEvent(new PointerEvent(t as string, { bubbles: true, cancelable: true, button: 0, pointerId: n as number, clientX: r.x + r.width / 2, clientY: r.y + r.height / 2 }));
    },
    [id, key, type, pointerId] as const,
  );

test('dip-switch-8: clicking a slider toggles exactly that position', async ({ page }) => {
  await open(page);
  const id = await place(page, 'dip-switch-8');
  await zoomTo(page, id, 3);
  // Not running: the click selects the part and sends nothing.
  await click(page, await centreOf(page, id, 'dip-hit', ['data-pos', '3']));
  expect(await sent(page, id)).toEqual({});
  await run(page);
  const state: Record<string, number> = {};
  for (const k of ZOOMS) {
    await zoomTo(page, id, k);
    for (const n of [1, 2, 5, 8, 2]) {
      await click(page, await centreOf(page, id, 'dip-hit', ['data-pos', String(n)]));
      state[`sw${n}`] = state[`sw${n}`] ? 0 : 1;
      expect(await sent(page, id), `zoom ${k} after sw${n}`).toEqual(state);
      await expect(page.locator(`[data-part="${id}"] [data-testid="dip-slot"][data-pos="${n}"]`)).toHaveAttribute('data-on', String(!!state[`sw${n}`]));
    }
  }
});

test('tilt-switch: click flips tilt 0/1', async ({ page }) => {
  await open(page);
  const id = await place(page, 'tilt-switch');
  await run(page);
  for (const k of ZOOMS) {
    await zoomTo(page, id, k);
    const c = await centreOf(page, id, 'tilt-ball');
    const before = (await sent(page, id)).tilt ?? 0;
    await click(page, c);
    expect((await sent(page, id)).tilt, `zoom ${k} first click`).toBe(1 - before);
    await expect(page.locator(`[data-part="${id}"] [data-testid="tilt-ball"]`)).toHaveAttribute('data-closed', String(before === 0));
    await click(page, c);
    expect((await sent(page, id)).tilt, `zoom ${k} second click`).toBe(before);
  }
});

test('keypad-4x4: a key is pressed while held, several keys can be held together', async ({ page }) => {
  await open(page);
  const id = await place(page, 'keypad-4x4');
  await run(page);
  for (const k of ZOOMS) {
    await zoomTo(page, id, k);
    // One key with the mouse.
    const k23 = await centreOf(page, id, 'keypad-hit', ['data-key', 'r2c3']);
    await page.mouse.move(k23[0], k23[1]);
    await page.mouse.down();
    expect(await held(page, id), `zoom ${k} mouse down`).toEqual(['key_r2c3']);
    // A second and third key (two more fingers) while the first is held.
    await fire(page, id, 'r2c1', 'pointerdown', 11);
    await fire(page, id, 'r4c4', 'pointerdown', 12);
    expect(await held(page, id), `zoom ${k} chord`).toEqual(['key_r2c1', 'key_r2c3', 'key_r4c4']);
    await fire(page, id, 'r2c1', 'pointerup', 11);
    expect(await held(page, id), `zoom ${k} one released`).toEqual(['key_r2c3', 'key_r4c4']);
    await page.mouse.up();
    await fire(page, id, 'r4c4', 'pointerup', 12);
    expect(await held(page, id), `zoom ${k} all released`).toEqual([]);
  }
  // Every key sends its own name.
  await zoomTo(page, id, 1);
  for (let r = 1; r <= 4; r++)
    for (let c = 1; c <= 4; c++) {
      await page.mouse.move(...(await centreOf(page, id, 'keypad-hit', ['data-key', `r${r}c${c}`])));
      await page.mouse.down();
      expect((await sent(page, id))[`key_r${r}c${c}`], `key r${r}c${c}`).toBe(1);
      await page.mouse.up();
      expect((await sent(page, id))[`key_r${r}c${c}`]).toBe(0);
    }
});

test('joystick: 2-axis drag sets x and y, release springs back, SW is momentary', async ({ page }) => {
  await open(page);
  const id = await place(page, 'joystick');
  await run(page);
  for (const k of ZOOMS) {
    await zoomTo(page, id, k);
    const c = await centreOf(page, id, 'joystick-grab');
    await page.mouse.move(c[0], c[1]);
    await page.mouse.down();
    // Far right and up: x = 1 (right), y = 0 (up).
    await page.mouse.move(c[0] + 12 * k, c[1] - 12 * k, { steps: 4 });
    let v = await sent(page, id);
    expect(v.x, `zoom ${k} x full`).toBeCloseTo(1, 2);
    expect(v.y, `zoom ${k} y full`).toBeCloseTo(0, 2);
    // Half way left, a bit down: both axes move independently.
    await page.mouse.move(c[0] - 2.3 * k, c[1] + 2.3 * k, { steps: 4 });
    v = await sent(page, id);
    expect(v.x, `zoom ${k} x quarter`).toBeCloseTo(0.25, 1);
    expect(v.y, `zoom ${k} y three quarters`).toBeCloseTo(0.75, 1);
    await page.mouse.up();
    v = await sent(page, id);
    expect([v.x, v.y], `zoom ${k} spring`).toEqual([0.5, 0.5]);
    // Push button.
    const sw = await centreOf(page, id, 'joystick-sw');
    await page.mouse.move(sw[0], sw[1]);
    await page.mouse.down();
    expect((await sent(page, id)).sw, `zoom ${k} sw down`).toBe(1);
    await page.mouse.up();
    expect((await sent(page, id)).sw, `zoom ${k} sw up`).toBe(0);
  }
});

for (const theme of ['light', 'dark'] as const) {
  test(`input parts at zoom 3 (${theme})`, async ({ page }) => {
    await open(page, theme);
    await run(page);
    for (const name of ['dip-switch-8', 'tilt-switch', 'keypad-4x4', 'joystick']) {
      const id = await place(page, name);
      await zoomTo(page, id, 3);
      if (name === 'dip-switch-8') for (const n of [2, 5, 6]) await click(page, await centreOf(page, id, 'dip-hit', ['data-pos', String(n)]));
      if (name === 'tilt-switch') await click(page, await centreOf(page, id, 'tilt-ball'));
      if (name === 'keypad-4x4') {
        await fire(page, id, 'r2c2', 'pointerdown', 31);
        await fire(page, id, 'r4c4', 'pointerdown', 32);
      }
      if (name === 'joystick') {
        const c = await centreOf(page, id, 'joystick-grab');
        await page.mouse.move(c[0], c[1]);
        await page.mouse.down();
        await page.mouse.move(c[0] + 3 * 3, c[1] - 2 * 3, { steps: 3 });
      }
      await page.mouse.move(2, 2);
      const g = await page.evaluate((pid) => {
        const s = (window as any).__pinboard;
        const q = s.geom(s.partById(pid));
        return { c: q.centre as P, h: q.half as P };
      }, id);
      const [cx, cy] = await toScreen(page, g.c);
      const pad = 18;
      await page.screenshot({
        path: `shots/inputs-${name}-${theme}.png`,
        clip: { x: Math.max(0, cx - g.h[0] * 3 - pad), y: Math.max(0, cy - g.h[1] * 3 - pad), width: g.h[0] * 6 + 2 * pad, height: g.h[1] * 6 + 2 * pad },
      });
      if (name === 'joystick') await page.mouse.up();
    }
  });
}
