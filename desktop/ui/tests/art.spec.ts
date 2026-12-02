import { test, type Page } from '@playwright/test';

const BASE = process.env.PB_BASE ?? `http://localhost:${process.env.PB_PORT ?? '4173'}`;
type Pt = [number, number];

const run = <T>(page: Page, expr: string): Promise<T> => page.evaluate((e) => new Function('s', `return ${e}`)((window as any).__pinboard), expr);

async function screen(page: Page, mm: Pt) {
  const c = page.getByTestId('canvas');
  const box = (await c.boundingBox())!;
  const k = Number(await c.getAttribute('data-zoom'));
  return { x: box.x + Number(await c.getAttribute('data-vx')) + mm[0] * k, y: box.y + Number(await c.getAttribute('data-vy')) + mm[1] * k };
}
async function zoomTo(page: Page, at: { x: number; y: number }, target: number) {
  const zoom = async () => Number(await page.getByTestId('canvas').getAttribute('data-zoom'));
  await page.mouse.move(at.x, at.y);
  for (let i = 0; i < 40 && Math.abs(Math.log((await zoom()) / target)) > 0.04; i++) {
    await page.mouse.wheel(0, -Math.max(-400, Math.min(400, Math.log(target / (await zoom())) / 0.0018)));
    await page.waitForTimeout(30);
  }
}
async function open(page: Page, board: string, theme: string) {
  await page.addInitScript((t) => localStorage.setItem('pinboard.theme', t), theme);
  await page.goto(BASE);
  await page.getByTestId(`board-${board}`).click();
  await page.getByTestId('board-art').waitFor();
  await page.waitForFunction(() => (window as any).__pinboard?.ready);
  await page.waitForTimeout(300);
}
const fit = async (page: Page) => {
  await page.evaluate(() => window.dispatchEvent(new Event('pinboard:fit')));
  await page.waitForTimeout(300);
};

for (const theme of ['light', 'dark'] as const) {
  test(`art: mega board, breadboard and wire ends ${theme}`, async ({ page }) => {
    await open(page, 'mega2560', theme);
    await run(page, 's.addBBFree("full")');
    const bb = await run<number>(page, 's.bbs[0].id');
    await fit(page);
    await page.waitForTimeout(250);
    await page.screenshot({ path: `shots/art-mega-fit-${theme}.png` });
    // Board lower-left (DC jack): the gold pads must be gone.
    await zoomTo(page, await screen(page, [6, 46]), 20);
    await page.screenshot({ path: `shots/art-mega-jack-${theme}.png` });
    await fit(page);
    // Breadboard region at ~300% (about 11 px per mm).
    const p = await run<Pt>(page, `s.holeMm(${bb}, 'e12')`);
    await zoomTo(page, await screen(page, p), 11);
    await page.screenshot({ path: `shots/art-bb-300-${theme}.png` });
    // Dupont wire close-up at ~600%.
    await page.getByTestId('part-wire-wire').click();
    const a = await run<Pt>(page, `s.holeMm(${bb}, 'a10')`);
    const b = await run<Pt>(page, `s.holeMm(${bb}, 'a16')`);
    const sa = await screen(page, a);
    const sb = await screen(page, b);
    await page.mouse.move(sa.x, sa.y);
    await page.mouse.down();
    await page.mouse.move((sa.x + sb.x) / 2, sa.y - 30, { steps: 4 });
    await page.mouse.move(sb.x, sb.y, { steps: 4 });
    await page.mouse.up();
    await page.keyboard.press('Escape');
    await zoomTo(page, await screen(page, a), 22);
    await page.screenshot({ path: `shots/art-wire-close-${theme}.png` });
  });
}

test('art: uno board lower-left', async ({ page }) => {
  await open(page, 'uno', 'light');
  await fit(page);
  await page.screenshot({ path: 'shots/art-uno-fit.png' });
  await zoomTo(page, await screen(page, [6, 46]), 20);
  await page.screenshot({ path: 'shots/art-uno-jack.png' });
});

test('art: all breadboard presets and rotation', async ({ page }) => {
  await open(page, 'uno', 'light');
  await run(page, 's.addBBFree("full")');
  await run(page, 's.addBBFree("half")');
  await run(page, 's.addBBFree("full_split")');
  await run(page, 's.addBBFree("mini")');
  await fit(page);
  await page.screenshot({ path: 'shots/art-presets.png' });
  for (const id of ['full', 'half', 'full_split', 'mini']) {
    const el = page.locator(`[data-preset="${id}"]`).first();
    await el.scrollIntoViewIfNeeded();
    const box = (await el.boundingBox())!;
    await zoomTo(page, { x: box.x + box.width / 2, y: box.y + box.height / 2 }, 9);
    await page.screenshot({ path: `shots/art-bb-${id}.png` });
    await fit(page);
  }
  await run(page, 's.rotateBB(s.bbs[1].id)');
  await fit(page);
  await page.screenshot({ path: 'shots/art-rotated.png' });
});
