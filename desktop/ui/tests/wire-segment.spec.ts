import { expect, test, type Page } from '@playwright/test';

const BASE = process.env.PB_BASE ?? process.env.BASE ?? `http://localhost:${process.env.PB_PORT ?? '4173'}`;
type Pt = [number, number];

async function view(page: Page) {
  const c = page.getByTestId('canvas');
  const box = (await c.boundingBox())!;
  return { box, k: Number(await c.getAttribute('data-zoom')), vx: Number(await c.getAttribute('data-vx')), vy: Number(await c.getAttribute('data-vy')) };
}
async function screen(page: Page, mm: Pt) {
  const v = await view(page);
  return { x: v.box.x + v.vx + mm[0] * v.k, y: v.box.y + v.vy + mm[1] * v.k };
}
const run = <T>(page: Page, expr: string): Promise<T> => page.evaluate((e) => new Function('s', `return ${e}`)((window as any).__pinboard), expr);
const orth = (p: Pt[]) => p.every((q, i) => i === 0 || Math.abs(q[0] - p[i - 1][0]) < 1e-6 || Math.abs(q[1] - p[i - 1][1]) < 1e-6);

async function zoomTo(page: Page, at: { x: number; y: number }, target: number) {
  const zoom = async () => Number(await page.getByTestId('canvas').getAttribute('data-zoom'));
  await page.mouse.move(at.x, at.y);
  for (let i = 0; i < 40 && Math.abs(Math.log((await zoom()) / target)) > 0.04; i++) {
    const f = Math.log(target / (await zoom()));
    await page.mouse.wheel(0, -Math.max(-400, Math.min(400, f / 0.0018)));
    await page.waitForTimeout(30);
  }
}

for (const rot of [0, 1]) {
  test(`middle wire segment drag snaps to the hole grid (breadboard rot ${rot})`, async ({ page }) => {
    await page.addInitScript(() => localStorage.setItem('pinboard.theme', 'light'));
    await page.goto(BASE);
    await page.getByTestId('board-uno').click();
    await page.getByTestId('board-art').waitFor();
    await page.waitForFunction(() => (window as any).__pinboard?.ready && (window as any).__pinboard.boardPins.length > 0);
    await page.waitForTimeout(300);
    await run(page, 's.addBBFree("full")');
    const bb = await run<number>(page, 's.bbs[0].id');
    await run(page, `s.poseBB(${bb}, s.bbs[0].x, s.bbs[0].y + ${rot ? 0 : 8}, ${rot})`);
    await page.evaluate(() => window.dispatchEvent(new Event('pinboard:fit')));
    await page.waitForTimeout(250);
    await run(page, `s.addWire({ kind: 'board', pin: 'D13' }, { kind: 'hole', bb: ${bb}, hole: 'a14' }, [])`);
    const d13 = await run<Pt>(page, 's.boardPinMm("D13")');
    const a14 = await run<Pt>(page, `s.holeMm(${bb}, 'a14')`);
    await zoomTo(page, await screen(page, [(d13[0] + a14[0]) / 2, (d13[1] + a14[1]) / 2]), 4);
    await run(page, `s.selection = { kind: 'wire', id: s.wires[0].id }`);
    const path = await run<Pt[]>(page, 's.wirePath(s.wires[0])');
    expect(path.length).toBe(4);
    const [p1, p2] = [path[1], path[2]];
    const vertical = Math.abs(p1[0] - p2[0]) < 1e-6;
    // Grab the middle of the selected wire's middle segment, pull it off-grid. The picker must not intercept.
    const g: Pt = [p1[0] + (p2[0] - p1[0]) * 0.5, p1[1] + (p2[1] - p1[1]) * 0.5];
    const from = await screen(page, g);
    await expect(page.getByTestId('wire-picker')).toBeVisible();
    const pk = (await page.getByTestId('wire-picker').boundingBox())!;
    expect(from.x < pk.x || from.x > pk.x + pk.width || from.y < pk.y || from.y > pk.y + pk.height).toBe(true);
    const k = (await view(page)).k;
    const d = 4.37 * 2.54 * k * 0.5 + 0.37 * 2.54 * k;
    const to = { x: from.x + (vertical ? d : 0), y: from.y + (vertical ? 0 : d) };
    await page.mouse.move(from.x, from.y);
    await expect(page.getByTestId('canvas')).toHaveCSS('cursor', vertical ? 'ew-resize' : 'ns-resize');
    await page.mouse.down();
    await page.mouse.move((from.x + to.x) / 2, (from.y + to.y) / 2, { steps: 3 });
    await page.mouse.move(to.x, to.y, { steps: 3 });
    await page.mouse.up();
    const after = await run<Pt[]>(page, 's.wirePath(s.wires[0])');
    expect(after[0]).toEqual(d13);
    expect(after[after.length - 1]).toEqual(a14);
    expect(orth(after)).toBe(true);
    const mid = await run<{ axis: 'x' | 'y'; v: number }>(page, 's.wires[0].mid');
    expect(mid.axis).toBe(vertical ? 'x' : 'y');
    const ai = mid.axis === 'x' ? 0 : 1;
    expect([a14[ai], d13[ai]].some((r) => Math.abs((mid.v - r) / 2.54 - Math.round((mid.v - r) / 2.54)) < 0.01)).toBe(true);
    expect(Math.abs(mid.v - (vertical ? p1[0] : p1[1]))).toBeGreaterThan(2);
    await page.mouse.move(10, 10);
    await page.screenshot({ path: `shots/wires-segment-rot${rot}.png` });
    await page.keyboard.press('Control+z');
    expect(await run<Pt[]>(page, 's.wirePath(s.wires[0])')).toEqual(path);
    await page.keyboard.press('Control+Shift+z');
    expect(await run<Pt[]>(page, 's.wirePath(s.wires[0])')).toEqual(after);
  });
}

for (const kind of ['z-end', 'straight'] as const) {
  test(`end segment drag snaps and keeps the pins attached (${kind})`, async ({ page }) => {
    await page.addInitScript(() => localStorage.setItem('pinboard.theme', 'light'));
    await page.goto(BASE);
    await page.getByTestId('board-uno').click();
    await page.getByTestId('board-art').waitFor();
    await page.waitForFunction(() => (window as any).__pinboard?.ready && (window as any).__pinboard.boardPins.length > 0);
    await page.waitForTimeout(300);
    await run(page, 's.addBBFree("full")');
    const bb = await run<number>(page, 's.bbs[0].id');
    await page.evaluate(() => window.dispatchEvent(new Event('pinboard:fit')));
    await page.waitForTimeout(250);
    const d13 = await run<Pt>(page, 's.boardPinMm("D13")');
    const endJson = kind === 'straight' ? `{ kind: 'board', pin: 'D0' }` : `{ kind: 'hole', bb: ${bb}, hole: 'a14' }`;
    await run(page, `s.addWire({ kind: 'board', pin: 'D13' }, ${endJson}, [])`);
    const tgt = await run<Pt>(page, kind === 'straight' ? 's.boardPinMm("D0")' : `s.holeMm(${bb}, 'a14')`);
    await zoomTo(page, await screen(page, [(d13[0] + tgt[0]) / 2, (d13[1] + tgt[1]) / 2]), 4);
    await run(page, `s.selection = { kind: 'wire', id: s.wires[0].id }`);
    const path = await run<Pt[]>(page, 's.wirePath(s.wires[0])');
    const [p0, p1] = [path[0], path[1]];
    const horizontal = Math.abs(p0[1] - p1[1]) < 1e-6;
    const len = Math.hypot(p1[0] - p0[0], p1[1] - p0[1]);
    expect(len).toBeGreaterThan(3);
    const g: Pt = [p0[0] + (p1[0] - p0[0]) * (kind === 'straight' ? 0.2 : 0.12), p0[1] + (p1[1] - p0[1]) * (kind === 'straight' ? 0.2 : 0.12)];
    const from = await screen(page, g);
    const k = (await view(page)).k;
    const off = 3.37 * 2.54 * k;
    const to = { x: from.x + (horizontal ? 0 : off), y: from.y + (horizontal ? off : 0) };
    await page.mouse.move(from.x, from.y);
    await expect(page.getByTestId('canvas')).toHaveCSS('cursor', horizontal ? 'ns-resize' : 'ew-resize');
    await page.mouse.down();
    await page.mouse.move((from.x + to.x) / 2, (from.y + to.y) / 2, { steps: 3 });
    await page.mouse.move(to.x, to.y, { steps: 3 });
    await page.mouse.up();
    const after = await run<Pt[]>(page, 's.wirePath(s.wires[0])');
    expect(after[0]).toEqual(d13);
    expect(after[after.length - 1]).toEqual(tgt);
    expect(orth(after)).toBe(true);
    expect(after.length).toBeGreaterThan(path.length - 1);
        const ai = horizontal ? 1 : 0;
    const moved = after[1][ai];
    expect(Math.abs(moved - p0[ai])).toBeGreaterThan(2);
    expect([p0[ai], tgt[ai]].some((r) => Math.abs((moved - r) / 2.54 - Math.round((moved - r) / 2.54)) < 0.01)).toBe(true);
    await page.mouse.move(10, 10);
    await page.screenshot({ path: `shots/wires-segment-${kind}.png` });
    await page.keyboard.press('Control+z');
    expect(await run<Pt[]>(page, 's.wirePath(s.wires[0])')).toEqual(path);
    await page.keyboard.press('Control+Shift+z');
    expect(await run<Pt[]>(page, 's.wirePath(s.wires[0])')).toEqual(after);
  });
}
