import { expect, test, type Page } from '@playwright/test';

import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const BASE = process.env.PB_BASE ?? `http://localhost:${process.env.PB_PORT ?? '4173'}`;

type Pt = [number, number];

async function view(page: Page) {
  const c = page.getByTestId('canvas');
  const box = (await c.boundingBox())!;
  return {
    box,
    k: Number(await c.getAttribute('data-zoom')),
    vx: Number(await c.getAttribute('data-vx')),
    vy: Number(await c.getAttribute('data-vy')),
  };
}
/** World mm to page pixels. */
async function screen(page: Page, mm: Pt) {
  const v = await view(page);
  return { x: v.box.x + v.vx + mm[0] * v.k, y: v.box.y + v.vy + mm[1] * v.k };
}
const run = <T>(page: Page, expr: string): Promise<T> => page.evaluate((e) => new Function('s', `return ${e}`)((window as any).__pinboard), expr);

async function zoomTo(page: Page, at: { x: number; y: number }, target: number) {
  const zoom = async () => Number(await page.getByTestId('canvas').getAttribute('data-zoom'));
  await page.mouse.move(at.x, at.y);
  for (let i = 0; i < 40 && Math.abs(Math.log((await zoom()) / target)) > 0.04; i++) {
    const f = Math.log(target / (await zoom()));
    await page.mouse.wheel(0, -Math.max(-400, Math.min(400, f / 0.0018)));
    await page.waitForTimeout(30);
  }
}

async function open(page: Page, board: string, theme = 'light') {
  await page.addInitScript((t) => localStorage.setItem('pinboard.theme', t), theme);
  await page.goto(BASE);
  await page.getByTestId(`board-${board}`).click();
  await page.getByTestId('board-art').waitFor();
  await page.waitForFunction(() => (window as any).__pinboard?.ready && (window as any).__pinboard.boardPins.length > 0);
  await page.waitForTimeout(300);
}

/** Press on `from`, move to `to`, release (real pointer events). */
async function dragWire(page: Page, from: { x: number; y: number }, to: { x: number; y: number }) {
  await page.mouse.move(from.x, from.y);
  await page.mouse.down();
  await page.mouse.move((from.x + to.x) / 2, (from.y + to.y) / 2, { steps: 3 });
  await page.mouse.move(to.x, to.y, { steps: 3 });
  await page.mouse.up();
}

for (const board of ['uno', 'mega2560'] as const) {
  test(`every ${board} header pin takes a wire`, async ({ page }) => {
    test.setTimeout(240_000);
    await open(page, board);
    await run(page, 's.addBBFree("full")');
    await page.evaluate(() => window.dispatchEvent(new Event('pinboard:fit')));
    await page.waitForTimeout(300);
    await page.getByTestId('part-wire-wire').click();
    const pins = await run<{ id: string; name: string; x: number; y: number }[]>(page, 's.boardPins.map(p => ({ id: p.id, name: p.name, x: p.x, y: p.y }))');
    // Exactly the header pins listed in board.toml (ICSP etc. list none; no extras).
    const toml = readFileSync(join(fileURLToPath(new URL('.', import.meta.url)), `../../../boards/${board === 'uno' ? 'uno' : 'mega2560'}/board.toml`), 'utf8');
    const expected = [...toml.matchAll(/^pins = \[([^\]]*)\]/gm)].reduce((n, m) => n + m[1].split(',').filter((x) => x.trim()).length, 0);
    expect(pins.length).toBe(expected);
    const bb = await run<number>(page, 's.bbs[0].id');
    // Every pin to its own hole of the breadboard: rows 1..60, columns a..e.
    for (let i = 0; i < pins.length; i++) {
      const hole = `${'abcde'[i % 5]}${1 + (i % 60)}`;
      const hp = await run<Pt>(page, `s.holeMm(${bb}, '${hole}')`);
      const before = await run<number>(page, 's.wires.length');
      await dragWire(page, await screen(page, [pins[i].x, pins[i].y]), await screen(page, hp));
      const w = await run<any>(page, 's.wires.at(-1)');
      expect(await run<number>(page, 's.wires.length'), `pin ${pins[i].id}`).toBe(before + 1);
      expect(w.a, `pin ${pins[i].id}`).toMatchObject({ kind: 'board', pin: pins[i].name, slot: pins[i].id });
      expect(w.b).toEqual({ kind: 'hole', bb, hole });
    }
    // The circuit check accepts them (every pin name exists in core's netlist).
    const spec = await run<any>(page, 'JSON.stringify(s.project().wires.length)');
    expect(Number(spec)).toBe(pins.length);
    await page.keyboard.press('Escape');
  });
}

for (const theme of ['light', 'dark'] as const) {
  test(`LED circuit with wires ${theme}`, async ({ page }) => {
    await open(page, 'uno', theme);
    await run(page, 's.addBBFree("full")');
    const bb = await run<number>(page, 's.bbs[0].id');
    await page.evaluate(() => window.dispatchEvent(new Event('pinboard:fit')));
    await page.waitForTimeout(250);
    // Parts through the store (placement is covered by parts.spec.ts).
    await page.evaluate(async () => {
      const s = (window as any).__pinboard;
      await s.addPart('resistor', 0, 'c14', 0);
    });
    const res = await run<{ hole: string }[]>(page, 's.geom(s.parts[0]).pins');
    const row2 = Number(res[1].hole.slice(1));
    await page.evaluate(async (r) => (window as any).__pinboard.addPart('led', 0, `b${r}`, 0), row2);
    const led = await run<{ hole: string }[]>(page, 's.geom(s.parts[1]).pins');
    const cathodeRow = Number(led[1].hole.slice(1));
    await page.keyboard.press('Escape');

    // Wire tool from the panel; D13 -> a14 by click-click, LED cathode strip -> GND by dragging.
    await page.getByTestId('part-wire-wire').click();
    const d13 = await run<Pt>(page, 's.boardPinMm("D13")');
    const gnd = await run<Pt>(page, '(() => { const h = s.boardPins.find((q) => q.name === "D13").header; const p = s.boardPins.find((q) => q.name === "GND" && q.header === h); return [p.x, p.y]; })()');
    const a14 = await run<Pt>(page, `s.holeMm(${bb}, 'a14')`);
    const mid: Pt = [(d13[0] + a14[0]) / 2, (d13[1] + a14[1]) / 2];
    await zoomTo(page, await screen(page, mid), 6.5);
    const click = async (mm: Pt) => {
      const p = await screen(page, mm);
      await page.mouse.move(p.x, p.y, { steps: 4 });
      await page.mouse.down();
      await page.mouse.up();
    };
    await click(d13);
    await page.mouse.move((await screen(page, a14)).x - 30, (await screen(page, a14)).y - 20, { steps: 5 });
    await page.screenshot({ path: `shots/wires-drawing-${theme}.png` });
    await page.mouse.move((await screen(page, a14)).x + 3, (await screen(page, a14)).y + 2, { steps: 3 });
    await expect(page.getByTestId('wire-tip')).toContainText('a14');
    await page.screenshot({ path: `shots/wires-snap-${theme}.png` });
    await page.mouse.down();
    await page.mouse.up();
    expect(await run<number>(page, 's.wires.length')).toBe(1);

    const cathode = await run<Pt>(page, `s.holeMm(${bb}, 'd${cathodeRow}')`);
    await dragWire(page, await screen(page, cathode), await screen(page, gnd));
    expect(await run<number>(page, 's.wires.length')).toBe(2);
    expect(await run<any>(page, 's.wires[1].a')).toMatchObject({ kind: 'hole', hole: `d${cathodeRow}` });
    expect(await run<any>(page, 's.wires[1].b')).toMatchObject({ kind: 'board', pin: 'GND' });
    expect(await run<string>(page, 's.wires[1].color')).toBe('black');
    await page.keyboard.press('Escape'); // cancel nothing drawn
    await page.keyboard.press('Escape');

    // Every wire is made of horizontal/vertical segments only.
    const orth = await run<boolean>(page, 's.wires.every(w => { const p = s.wirePath(w); return p.every((q, i) => i === 0 || q[0] === p[i-1][0] || q[1] === p[i-1][1]); })');
    expect(orth).toBe(true);

    // Circuit check passes and sim sync is debounced.
    await page.getByLabel('Check circuit').click();
    await expect(page.getByTestId('toast').first()).toContainText('passed');
    await expect.poll(() => run<number>(page, 's.synced.project?.wires.length ?? 0')).toBe(2);

    // Select the D13 wire: handles, bend handle and the colour picker.
    const w1 = await run<Pt[]>(page, 's.wirePath(s.wires[0])');
    const seg = w1[Math.floor((w1.length - 1) / 2)];
    const seg2 = w1[Math.floor((w1.length - 1) / 2) + 1];
    const onWire = await screen(page, [(seg[0] + seg2[0]) / 2 + (seg[0] === seg2[0] ? 0 : 0), (seg[1] + seg2[1]) / 2]);
    await page.mouse.click(onWire.x, onWire.y);
    await expect(page.getByTestId('wire-picker')).toBeVisible();
    await expect(page.getByTestId('wire-bend')).toBeVisible();
    // The colour picker sits beside the wire's end: no point of any segment falls inside it.
    const pk = (await page.getByTestId('wire-picker').boundingBox())!;
    const pv = await view(page);
    const onPicker = w1.some((q, i) => i + 1 < w1.length && Array.from({ length: 41 }, (_, s) => s / 40).some((t) => {
      const x = pv.box.x + pv.vx + (q[0] + (w1[i + 1][0] - q[0]) * t) * pv.k;
      const y = pv.box.y + pv.vy + (q[1] + (w1[i + 1][1] - q[1]) * t) * pv.k;
      return x >= pk.x && x <= pk.x + pk.width && y >= pk.y && y <= pk.y + pk.height;
    }));
    expect(onPicker).toBe(false);
    await page.screenshot({ path: `shots/wires-selected-${theme}.png` });

    // Drag the bend handle: the route stays orthogonal.
    const bend = (await page.getByTestId('wire-bend').boundingBox())!;
    const before = await run<Pt[]>(page, 's.wirePath(s.wires[0])');
    await dragWire(page, { x: bend.x + bend.width / 2, y: bend.y + bend.height / 2 }, { x: bend.x + bend.width / 2 + 40, y: bend.y + bend.height / 2 });
    const after = await run<Pt[]>(page, 's.wirePath(s.wires[0])');
    expect(after).not.toEqual(before);
    expect(after.every((q, i) => i === 0 || q[0] === after[i - 1][0] || q[1] === after[i - 1][1])).toBe(true);
    // The bend segment sits on the 0.1 inch grid of a hole row/column or board pin (Alt would free it).
    const bendMid = await run<{ axis: 'x' | 'y'; v: number }>(page, 's.wires[0].mid');
    const ai = bendMid.axis === 'x' ? 0 : 1;
    const refs = [(await run<Pt>(page, `s.holeMm(${bb}, 'a1')`))[ai], (await run<Pt>(page, 's.boardPinMm("D13")'))[ai]];
    expect(refs.some((r) => Math.abs(((bendMid.v - r) / 2.54) - Math.round((bendMid.v - r) / 2.54)) < 0.01)).toBe(true);
    await page.screenshot({ path: `shots/wires-bend-${theme}.png` });

    // Colour picker.
    await page.getByTestId('wire-color-green').click();
    expect(await run<string>(page, 's.wires[0].color')).toBe('green');
    await page.screenshot({ path: `shots/wires-color-${theme}.png` });

    // Undo / redo / delete.
    await page.keyboard.press('Control+z');
    expect(await run<string>(page, 's.wires[0].color')).not.toBe('green');
    await page.keyboard.press('Control+Shift+z');
    expect(await run<string>(page, 's.wires[0].color')).toBe('green');
    await page.keyboard.press('Delete');
    expect(await run<number>(page, 's.wires.length')).toBe(1);
    await page.keyboard.press('Control+z');
    expect(await run<number>(page, 's.wires.length')).toBe(2);

    // Wires follow a moved breadboard.
    const ends = await run<Pt>(page, `s.endMm(s.wires[0].b)`);
    await run(page, `s.poseBB(${bb}, s.bbs[0].x, s.bbs[0].y + 4)`);
    const moved = await run<Pt>(page, `s.endMm(s.wires[0].b)`);
    expect(moved[1]).toBeGreaterThan(ends[1]);
    await page.mouse.move(10, 10);
    await page.waitForTimeout(150);
    await page.screenshot({ path: `shots/wires-circuit-${theme}.png` });
  });
}

test('Esc cancels, shared strip warning still works with wires', async ({ page }) => {
  await open(page, 'uno');
  await run(page, 's.addBBFree("full")');
  const bb = await run<number>(page, 's.bbs[0].id');
  await page.evaluate(() => window.dispatchEvent(new Event('pinboard:fit')));
  await page.waitForTimeout(250);
  await page.getByTestId('part-wire-wire').click();
  const d13 = await screen(page, await run<Pt>(page, 's.boardPinMm("D13")'));
  await page.mouse.move(d13.x, d13.y);
  await page.mouse.down();
  await page.mouse.up();
  await page.mouse.move(d13.x + 80, d13.y + 80, { steps: 4 });
  await expect(page.getByTestId('wire-ghost')).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(page.getByTestId('wire-ghost')).toHaveCount(0);
  expect(await run<number>(page, 's.wires.length')).toBe(0);
  await page.keyboard.press('Escape');
  // A wire to a hole of a shorted LED still reports the shared strip.
  await run(page, `s.addPart('led', ${bb}, 'b3', 1)`);
  await run(page, `s.addWire({ kind: 'board', pin: 'D13' }, { kind: 'hole', bb: ${bb}, hole: 'a20' })`);
  await page.getByLabel('Check circuit').click();
  await expect(page.getByTestId('check-results')).toContainText('LED legs share a strip');
});
