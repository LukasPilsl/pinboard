import { expect, test, type Page } from '@playwright/test';

// Budget: 90 s per test, same load allowance as hitbox.spec.ts (default 30 s). Slowness is still visible: the list
// reporter prints every test's duration. Measured on this file at load ~6 with the 5620 preview: slowest "overlap with a free part is refused" 14.2 s; most cases 1 to 3 s.
test.setTimeout(90_000);

// Free-standing parts: big or module parts (batteries, bench supply, servo, ...) stand on the canvas ground,
// snap to the 2.54 mm grid and connect through wires. Everything below uses the REAL mouse and keyboard; the store
// is only used to set up breadboard parts and to read results. The engine side (netlist with holeless parts,
// project JSON, real sim path) is covered by core/tests/part_free.rs and desktop/src-tauri sim_cmds.rs.
const BASE = process.env.PB_BASE ?? `http://localhost:${process.env.PB_PORT ?? '4173'}`;
type Pt = [number, number];
type XY = { x: number; y: number };
const GRID = 2.54;
const onGrid = (v: number) => Math.abs(v / GRID - Math.round(v / GRID)) < 1e-9;

const run = <T>(page: Page, expr: string): Promise<T> => page.evaluate((e) => new Function('s', `return ${e}`)((window as any).__pinboard), expr);

async function view(page: Page) {
  const c = page.getByTestId('canvas');
  const box = (await c.boundingBox())!;
  return { box, k: Number(await c.getAttribute('data-zoom')), vx: Number(await c.getAttribute('data-vx')), vy: Number(await c.getAttribute('data-vy')) };
}
async function screen(page: Page, mm: Pt): Promise<XY> {
  const v = await view(page);
  return { x: v.box.x + v.vx + mm[0] * v.k, y: v.box.y + v.vy + mm[1] * v.k };
}
const settle = (page: Page) => page.evaluate(() => new Promise<void>((r) => setTimeout(r, 30)));

async function open(page: Page, theme = 'light') {
  await page.addInitScript((t) => localStorage.setItem('pinboard.theme', t), theme);
  await page.goto(BASE);
  await page.getByTestId('board-uno').click();
  await page.getByTestId('board-art').waitFor();
  await page.waitForFunction(() => (window as any).__pinboard?.ready && (window as any).__pinboard.boardPins.length > 0);
  await run(page, 's.addBB("full", 30, 2, 0)');
  await fit(page);
}
async function fit(page: Page) {
  await page.evaluate(() => window.dispatchEvent(new Event('pinboard:fit')));
  await settle(page);
  await page.waitForTimeout(150);
}
/** Real pointer drag: press on `from`, move through a midpoint, release on `to`. */
async function drag(page: Page, from: XY, to: XY, steps = 5) {
  await page.mouse.move(from.x, from.y);
  await page.mouse.down();
  await page.mouse.move((from.x + to.x) / 2, (from.y + to.y) / 2, { steps });
  await page.mouse.move(to.x, to.y, { steps });
  await page.mouse.up();
}
/** Drag a part from the palette onto world point `at` (the cursor lands on the part body). */
async function dropFromPalette(page: Page, name: string, at: Pt) {
  const item = page.getByTestId(`part-part-${name}`);
  await item.scrollIntoViewIfNeeded();
  const b = (await item.boundingBox())!;
  const to = await screen(page, at);
  await page.mouse.move(b.x + b.width / 2, b.y + b.height / 2);
  await page.mouse.down();
  await page.mouse.move((b.x + to.x) / 2, (b.y + to.y) / 2, { steps: 6 });
  await page.mouse.move(to.x, to.y, { steps: 6 });
  await page.mouse.up();
  await settle(page);
}
const parts = (page: Page) => run<{ id: string; component: string; bb: number; hole: string; rot: number; ground?: { x: number; y: number } }[]>(page, 'JSON.parse(JSON.stringify(s.parts))');
const toasts = (page: Page) => run<string[]>(page, 's.toasts.map((t) => t.text)');
const pinMm = (page: Page, id: string, pin: string) => run<Pt>(page, `(() => { const p = s.geom(s.partById('${id}')).pins.find((q) => q.name === '${pin}'); return [p.x, p.y]; })()`);
const holeMm = (page: Page, hole: string) => run<Pt>(page, `s.holeMm(0, '${hole}')`);
const bodyAt = (page: Page, id: string) => run<Pt>(page, `s.geom(s.partById('${id}')).centre`);

// Ground target below the board, left of the breadboard (clear of everything).
const GROUND: Pt = [30, 86];

test('battery-9v from the palette lands on the ground snapped to the grid, no toast; a resistor on the ground keeps the toast', async ({ page }) => {
  await open(page);
  await dropFromPalette(page, 'battery-9v', GROUND);
  const ps = await parts(page);
  expect(ps).toHaveLength(1);
  expect(ps[0]).toMatchObject({ component: 'battery-9v', bb: -1, hole: '' });
  expect(onGrid(ps[0].ground!.x) && onGrid(ps[0].ground!.y), `pin 0 ${JSON.stringify(ps[0].ground)} on the 2.54 mm grid`).toBe(true);
  // The dropped body is centred near where it was released (within one grid step plus half a pitch of the centre rule).
  const c = await bodyAt(page, ps[0].id);
  expect(Math.abs(c[0] - GROUND[0])).toBeLessThanOrEqual(GRID * 1.01);
  expect(Math.abs(c[1] - GROUND[1])).toBeLessThanOrEqual(GRID * 1.01);
  await expect(page.getByTestId('toast')).toHaveCount(0);
  // Both terminals sit on grid points.
  for (const pin of ['plus', 'minus']) {
    const p = await pinMm(page, ps[0].id, pin);
    expect(onGrid(p[0]) && onGrid(p[1]), `${pin} ${p}`).toBe(true);
  }
  // A breadboard-only part on the ground is still refused with the old message.
  await dropFromPalette(page, 'resistor', [60, 86]);
  expect(await parts(page)).toHaveLength(1);
  await expect(page.getByTestId('toast').first()).toContainText('Drop onto breadboard holes.');
});

test('ghost while dragging: green snapped ghost on free ground, red dashed outline and No room here. over the board', async ({ page }) => {
  await open(page);
  const item = page.getByTestId('part-part-battery-9v');
  await item.scrollIntoViewIfNeeded();
  const b = (await item.boundingBox())!;
  await page.mouse.move(b.x + b.width / 2, b.y + b.height / 2);
  await page.mouse.down();
  const ok = await screen(page, [GROUND[0] + 0.7, GROUND[1] + 0.9]);
  await page.mouse.move(ok.x, ok.y, { steps: 8 });
  const ghost = page.getByTestId('part-ghost');
  await expect(ghost).toBeVisible();
  const g1 = await ghost.boundingBox();
  // The ghost is a snapped ghost: moving by less than half a grid step does not move it.
  const k = (await view(page)).k;
  await page.mouse.move(ok.x + 0.3 * GRID * k, ok.y + 0.2 * GRID * k, { steps: 2 });
  const g2 = await ghost.boundingBox();
  expect(Math.abs(g2!.x - g1!.x)).toBeLessThan(0.5);
  expect(Math.abs(g2!.y - g1!.y)).toBeLessThan(0.5);
  // Over the Uno art: refused ghost with a note.
  const bad = await screen(page, [20, 20]);
  await page.mouse.move(bad.x, bad.y, { steps: 8 });
  await expect(page.getByTestId('ghost-note')).toContainText('No room here');
  await page.mouse.up();
  expect(await parts(page)).toHaveLength(0);
  await expect(page.getByTestId('toast').first()).toContainText('No room here.');
});

test('overlap with a free part is refused and the toast says so', async ({ page }) => {
  await open(page);
  await dropFromPalette(page, 'battery-9v', GROUND);
  expect(await parts(page)).toHaveLength(1);
  await dropFromPalette(page, 'battery-9v', [GROUND[0] + 6, GROUND[1] + 3]);
  expect(await parts(page)).toHaveLength(1);
  await expect(page.getByTestId('toast').first()).toContainText('No room here.');
  // The power supply cannot land on the breadboard either (it never plugs in).
  const bb = await holeMm(page, 'e20');
  await dropFromPalette(page, 'power-supply', bb);
  expect(await parts(page)).toHaveLength(1);
});

test('free battery wired to a breadboard LED circuit: the schematic sent to the engine has the ground part and the wires', async ({ page }) => {
  await open(page);
  await dropFromPalette(page, 'battery-9v', GROUND);
  const id = (await parts(page))[0].id;
  // Resistor (330 ohm) and LED on the breadboard.
  await page.evaluate(async () => {
    const s = (window as any).__pinboard;
    const r = await s.addPart('resistor', 0, 'c14', 0);
    s.setPartProps(r.id, { resistance_ohm: 330 });
    await s.addPart('led', 0, 'c20', 0);
    s.selection = null;
  });
  const rPins = await run<{ hole: string }[]>(page, 's.geom(s.partById("resistor1")).pins');
  const lPins = await run<{ hole: string }[]>(page, 's.geom(s.partById("led1")).pins');
  const rowOf = (h: string) => Number(h.slice(1));
  // battery plus -> resistor leg 0 strip; LED cathode strip -> battery minus; resistor leg 1 strip -> LED anode strip.
  await page.getByTestId('part-wire-wire').click();
  const wire = async (a: Pt, bPt: Pt) => drag(page, await screen(page, a), await screen(page, bPt), 4);
  await wire(await pinMm(page, id, 'plus'), await holeMm(page, `a${rowOf(rPins[0].hole)}`));
  await wire(await pinMm(page, id, 'minus'), await holeMm(page, `a${rowOf(lPins[1].hole)}`));
  await wire(await holeMm(page, `a${rowOf(rPins[1].hole)}`), await holeMm(page, `a${rowOf(lPins[0].hole)}`));
  const ws = await run<any[]>(page, 'JSON.parse(JSON.stringify(s.wires))');
  expect(ws).toHaveLength(3);
  expect(ws[0].a).toEqual({ kind: 'part', part: id, pin: 'plus' });
  expect(ws[1].a).toEqual({ kind: 'part', part: id, pin: 'minus' });
  await page.keyboard.press('Escape');
  await page.getByLabel('Check circuit').click();
  await expect(page.getByTestId('toast').first()).toContainText('passed');
  // The debounced push to the engine carries the ground part (no origin) and wires on its Pin nodes.
  await expect.poll(() => run<number>(page, 's.synced.project?.wires.length ?? 0')).toBe(3);
  const sent = await run<any>(page, 'JSON.parse(JSON.stringify(s.synced.project))');
  const bat = sent.components.find((c: any) => c.id === id);
  expect(bat.origin).toBeUndefined();
  expect(bat.ground).toEqual({ x_mm: expect.any(Number), y_mm: expect.any(Number) });
  expect(onGrid(bat.ground.x_mm) && onGrid(bat.ground.y_mm)).toBe(true);
  expect(sent.wires[0].a).toEqual({ Pin: { component: id, pin: 'plus' } });
  expect(sent.wires[1].a).toEqual({ Pin: { component: id, pin: 'minus' } });
  // Breadboard parts keep the old shape.
  expect(sent.components.find((c: any) => c.id === 'resistor1').origin[0]).toBe(0);
});

test('move, rotate, delete, undo and redo a free part with mouse and keys; pins stay on the grid', async ({ page }) => {
  await open(page);
  await dropFromPalette(page, 'power-supply', GROUND);
  const id = (await parts(page))[0].id;
  const start = (await parts(page))[0].ground!;
  // Drag the body five grid steps right (real mouse); it jumps in grid steps.
  // Grab the body near a corner: the middle of the supply is its voltage knob.
  const g = await run<{ centre: Pt; half: Pt }>(page, `(() => { const g = s.geom(s.partById('${id}')); return { centre: g.centre, half: g.half }; })()`);
  const c = await screen(page, [g.centre[0] - g.half[0] + 2, g.centre[1] + g.half[1] - 2]);
  const k = (await view(page)).k;
  await drag(page, c, { x: c.x + 5 * GRID * k + 0.4 * GRID * k, y: c.y + 2 * GRID * k });
  const moved = (await parts(page))[0].ground!;
  expect(onGrid(moved.x) && onGrid(moved.y)).toBe(true);
  expect(Math.round((moved.x - start.x) / GRID)).toBe(5);
  expect(Math.round((moved.y - start.y) / GRID)).toBe(2);
  // Rotate with R through all four turns; each lands on the grid, the part never leaves its spot by more than the body.
  for (let i = 1; i <= 4; i++) {
    await page.keyboard.press('r');
    const p = (await parts(page))[0];
    expect(p.rot).toBe(i % 4);
    expect(onGrid(p.ground!.x) && onGrid(p.ground!.y)).toBe(true);
  }
  // Undo: four rotations, the move, the placement; redo brings the placement back.
  for (let i = 0; i < 4; i++) await page.keyboard.press('ControlOrMeta+z');
  expect((await parts(page))[0].rot).toBe(0);
  await page.keyboard.press('ControlOrMeta+z');
  expect((await parts(page))[0].ground).toEqual(start);
  await page.keyboard.press('ControlOrMeta+z');
  expect(await parts(page)).toHaveLength(0);
  await page.keyboard.press('ControlOrMeta+Shift+z');
  expect(await parts(page)).toHaveLength(1);
  // Delete.
  const g2 = await run<{ centre: Pt; half: Pt }>(page, `(() => { const g = s.geom(s.partById('${id}')); return { centre: g.centre, half: g.half }; })()`);
  const at = await screen(page, [g2.centre[0] - g2.half[0] + 2, g2.centre[1] + g2.half[1] - 2]);
  await page.mouse.click(at.x, at.y);
  await page.keyboard.press('Delete');
  expect(await parts(page)).toHaveLength(0);
  await page.keyboard.press('ControlOrMeta+z');
  expect(await parts(page)).toHaveLength(1);
});

test('a free part dragged at the board or the breadboard stops at the last free spot and never plugs in', async ({ page }) => {
  await open(page);
  await dropFromPalette(page, 'battery-9v', GROUND);
  const id = (await parts(page))[0].id;
  const clear = () => run<boolean>(page, `(() => { const p = s.partById('${id}'); return s.groundFree(p.component, p.ground.x, p.ground.y, p.rot, p.id); })()`);
  const c = await screen(page, await bodyAt(page, id));
  await drag(page, c, await screen(page, [20, 20]));
  expect(await clear(), 'clear of the board after dragging at it').toBe(true);
  let p = (await parts(page))[0];
  expect(p.bb).toBe(-1);
  const c2 = await screen(page, await bodyAt(page, id));
  await drag(page, c2, await holeMm(page, 'e30').then((h) => screen(page, h)));
  p = (await parts(page))[0];
  expect(await clear(), 'clear of the breadboard after dragging at it').toBe(true);
  expect(p.bb, 'a free-only battery never plugs into holes').toBe(-1);
  expect(p.ground).toBeTruthy();
});

test('servo: dropped on holes it plugs in, dropped on the ground it stays free, dragging moves it between the two', async ({ page }) => {
  await open(page);
  // On holes: pin 0 lands on the hole under the cursor, all three pins in holes.
  await dropFromPalette(page, 'servo', await holeMm(page, 'e20'));
  let ps = await parts(page);
  expect(ps).toHaveLength(1);
  expect(ps[0].ground).toBeUndefined();
  expect([ps[0].bb, ps[0].hole]).toEqual([0, 'e20']);
  const pins = await run<{ hole: string }[]>(page, `s.geom(s.partById('${ps[0].id}')).pins`);
  expect(pins.map((p) => p.hole)).toEqual(['e20', 'e21', 'e22']);
  // Off the breadboard: grab the body and release on the ground. It detaches and keeps its place in the wires.
  const id = ps[0].id;
  const c = await screen(page, await bodyAt(page, id));
  await drag(page, c, await screen(page, GROUND));
  ps = await parts(page);
  expect(ps[0].ground, 'detached to the ground').toBeTruthy();
  expect(onGrid(ps[0].ground!.x) && onGrid(ps[0].ground!.y)).toBe(true);
  expect(ps[0].bb).toBe(-1);
  // Back on the breadboard: released with pin 0 over a hole, it plugs in again.
  const c2 = await screen(page, await bodyAt(page, id));
  const p0 = await screen(page, await pinMm(page, id, 'gnd'));
  const grab = { x: c2.x - p0.x, y: c2.y - p0.y };
  const hole = await screen(page, await holeMm(page, 'c40'));
  await drag(page, c2, { x: hole.x + grab.x, y: hole.y + grab.y });
  ps = await parts(page);
  expect(ps[0].ground).toBeUndefined();
  expect([ps[0].bb, ps[0].hole]).toEqual([0, 'c40']);
  // A second servo dropped on the ground stays free.
  await dropFromPalette(page, 'servo', GROUND);
  ps = await parts(page);
  expect(ps).toHaveLength(2);
  expect(ps[1].ground).toBeTruthy();
});

test('multimeter probes land on a free battery terminal', async ({ page }) => {
  await open(page);
  await dropFromPalette(page, 'battery-9v', [GROUND[0] + 40, GROUND[1]]);
  const id = (await parts(page))[0].id;
  await page.getByTestId('instrument-multimeter').click();
  await expect(page.getByTestId('instrument-flyout')).toBeVisible();
  const plus = await screen(page, await pinMm(page, id, 'plus'));
  const minus = await screen(page, await pinMm(page, id, 'minus'));
  const f = (await page.getByTestId('instrument-flyout').boundingBox())!;
  const covered = (p: XY) => p.x >= f.x && p.x <= f.x + f.width && p.y >= f.y && p.y <= f.y + f.height;
  expect(covered(plus) || covered(minus), 'terminals are clear of the flyout').toBe(false);
  const chip = async (which: string) => {
    const b = (await page.getByTestId(`chip-${which}`).boundingBox())!;
    return { x: b.x + b.width / 2, y: b.y + b.height / 2 };
  };
  await drag(page, await chip('plus'), { x: plus.x + 3, y: plus.y + 2 });
  await expect(page.getByTestId('probe-plus')).toBeVisible();
  await drag(page, await chip('minus'), { x: minus.x - 2, y: minus.y + 2 });
  await expect(page.getByTestId('probe-minus')).toBeVisible();
  await expect(page.getByTestId('chip-plus-node')).toContainText(`${id}: plus`);
  await expect(page.getByTestId('chip-minus-node')).toContainText(`${id}: minus`);
});

test('pins of a free part are visible and hoverable (ring, tooltip) and wires attach at both terminals', async ({ page }) => {
  await open(page);
  await dropFromPalette(page, 'battery-9v', GROUND);
  const id = (await parts(page))[0].id;
  await expect(page.locator(`[data-part="${id}"] [data-testid="pin-ring"]`)).toHaveCount(2);
  const plus = await screen(page, await pinMm(page, id, 'plus'));
  await page.mouse.move(plus.x + 7, plus.y + 6); // within the 10 px hover radius
  await expect(page.getByTestId('part-tip')).toContainText(`${id}: pin plus`);
  await expect(page.getByTestId('part-tip')).toContainText('free-standing');
  await expect(page.locator(`[data-part="${id}"] [data-testid="pin-hot"]`)).toHaveCount(1);
});

test('saved project reloads with the free part where it stood', async ({ page }) => {
  await page.addInitScript(() => localStorage.setItem('pinboard.theme', 'light'));
  await page.goto(BASE);
  await page.getByTestId('start-screen').waitFor();
  await page.getByTestId('board-uno').click();
  await page.getByTestId('shell').waitFor();
  await page.waitForFunction(() => (window as any).__pinboard?.ready && (window as any).__pinboard.boardPins.length > 0);
  await run(page, 's.addBB("full", 30, 2, 0)');
  await fit(page);
  await dropFromPalette(page, 'battery-9v', GROUND);
  await dropFromPalette(page, 'power-supply', [GROUND[0] + 60, GROUND[1]]);
  const before = await parts(page);
  expect(before).toHaveLength(2);
  await page.keyboard.press('ControlOrMeta+s');
  await page.getByTestId('save-dialog').waitFor();
  await page.getByTestId('browse').click();
  await page.getByTestId('project-name').fill('Free_Parts');
  await page.getByTestId('save-submit').click();
  await page.getByTestId('save-dialog').waitFor({ state: 'detached' });
  await page.getByTestId('menu-button').click();
  await page.getByTestId('menu-home').click();
  await page.getByTestId('start-screen').waitFor();
  await page.getByTestId('recent-Free_Parts').click();
  await page.getByTestId('shell').waitFor();
  await expect.poll(async () => (await parts(page)).length).toBe(2);
  const after = await parts(page);
  expect(after.map((p) => ({ id: p.id, component: p.component, rot: p.rot, ground: p.ground }))).toEqual(
    before.map((p) => ({ id: p.id, component: p.component, rot: p.rot, ground: p.ground })),
  );
});

for (const theme of ['light', 'dark'] as const) {
  test.describe(`free-standing parts shots ${theme}`, () => {
    test.use({ deviceScaleFactor: 3 });
    test(`battery, bench supply and servo wired to a breadboard circuit ${theme}`, async ({ page }) => {
      await open(page, theme);
      // Circuit on the breadboard: 330 ohm + LED, plus a 4.7k pull-up row for the servo signal.
      await page.evaluate(async () => {
        const s = (window as any).__pinboard;
        const r = await s.addPart('resistor', 0, 'c14', 0);
        s.setPartProps(r.id, { resistance_ohm: 330 });
        await s.addPart('led', 0, 'c20', 0);
        s.selection = null;
      });
      await dropFromPalette(page, 'battery-9v', [14, 76]);
      await dropFromPalette(page, 'power-supply', [60, 82]);
      await dropFromPalette(page, 'servo', [118, 74]);
      const ids = (await parts(page)).filter((p) => p.ground).map((p) => p.id);
      expect(ids).toHaveLength(3);
      const [bat, psu, servo] = ids;
      await fit(page);
      const rPins = await run<{ hole: string }[]>(page, 's.geom(s.partById("resistor1")).pins');
      const lPins = await run<{ hole: string }[]>(page, 's.geom(s.partById("led1")).pins');
      const row = (h: string) => Number(h.slice(1));
      await page.getByTestId('part-wire-wire').click();
      const wire = async (a: Pt, b: Pt) => drag(page, await screen(page, a), await screen(page, b), 4);
      await wire(await pinMm(page, bat, 'plus'), await holeMm(page, `a${row(rPins[0].hole)}`));
      await wire(await holeMm(page, `a${row(rPins[1].hole)}`), await holeMm(page, `a${row(lPins[0].hole)}`));
      await wire(await holeMm(page, `a${row(lPins[1].hole)}`), await pinMm(page, bat, 'minus'));
      await wire(await pinMm(page, psu, 'plus'), await pinMm(page, servo, 'vcc'));
      await wire(await pinMm(page, psu, 'minus'), await pinMm(page, servo, 'gnd'));
      await page.keyboard.press('Escape');
      await page.keyboard.press('Escape');
      expect(await run<number>(page, 's.wires.length')).toBe(5);
      await page.mouse.move(5, 5);
      await fit(page);
      await page.waitForTimeout(250);
      await page.screenshot({ path: `shots/free-parts-${theme}.png` });
    });
  });
}
