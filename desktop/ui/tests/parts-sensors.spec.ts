import { expect, test, type Page } from '@playwright/test';

// ldr, ntc-10k, trimmer, slide-pot: the input slider and the drag gesture move the value (art, text and
// mock simulation agree) at zoom 0.5, 1 and 3; plus screenshots of all four at zoom 3 in both themes.
const BASE = process.env.PB_BASE ?? `http://localhost:${process.env.PB_PORT ?? '4173'}`;
const ZOOMS = [0.5, 1, 3];

interface Spec {
  name: string;
  input: string;
  art: string; // data-testid carrying the art's value attribute
  attr: string;
  def: number;
  lo: string; // formatted text at slider 0
  hi: string; // formatted text at slider 1
  mid: string; // formatted text at slider 0.5
}
const PARTS: Spec[] = [
  { name: 'ldr', input: 'light', art: 'ldr-art', attr: 'data-light', def: 0.5, lo: '0.01 lux', mid: '10.0 lux', hi: '10000 lux' },
  { name: 'ntc-10k', input: 'temperature', art: 'ntc-art', attr: 'data-temperature', def: 45 / 140, lo: '-20.0 °C', mid: '50.0 °C', hi: '120.0 °C' },
  { name: 'trimmer', input: 'position', art: 'trimmer-screw', attr: 'data-position', def: 0.5, lo: '0.00 V (0%)', mid: '2.50 V (50%)', hi: '5.00 V (100%)' },
  { name: 'slide-pot', input: 'position', art: 'slide-knob', attr: 'data-position', def: 0.5, lo: '0.00 V (0%)', mid: '2.50 V (50%)', hi: '5.00 V (100%)' },
];

async function open(page: Page, theme: 'light' | 'dark' = 'light') {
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

const place = (page: Page, name: string, anchor: string) =>
  page.evaluate(async ([n, a]) => ((await (window as any).__pinboard.addPart(n, 0, a, 0))?.id ?? null) as string | null, [name, anchor] as const);

const view = async (page: Page) => {
  const c = page.getByTestId('canvas');
  const b = (await c.boundingBox())!;
  return { ox: b.x + Number(await c.getAttribute('data-vx')), oy: b.y + Number(await c.getAttribute('data-vy')), k: Number(await c.getAttribute('data-zoom')) };
};

async function zoomTo(page: Page, at: [number, number], target: number) {
  const zoom = async () => Number(await page.getByTestId('canvas').getAttribute('data-zoom'));
  await page.mouse.move(at[0], at[1]);
  for (let i = 0; i < 60 && Math.abs(Math.log((await zoom()) / target)) > 0.03; i++) {
    const f = Math.log(target / (await zoom()));
    await page.mouse.wheel(0, -Math.max(-400, Math.min(400, f / 0.0018)));
    await page.waitForTimeout(30);
  }
}

/** Fit, then zoom to `k` around the part; returns the screen position of its body centre. */
async function frame(page: Page, id: string, k: number) {
  await page.getByRole('button', { name: 'Fit to view' }).click();
  await page.waitForTimeout(150);
  const centre = () => page.evaluate((pid) => { const s = (window as any).__pinboard; return s.geom(s.partById(pid)).centre as [number, number]; }, id);
  const toScreen = async (mm: [number, number]): Promise<[number, number]> => {
    const v = await view(page);
    return [v.ox + mm[0] * v.k, v.oy + mm[1] * v.k];
  };
  await zoomTo(page, await toScreen(await centre()), k);
  await page.waitForTimeout(100);
  return toScreen(await centre());
}

const mockInput = (page: Page, id: string, input: string) => page.evaluate(([i, n]) => (window as any).__mockSim.inputs[i]?.[n] as number | undefined, [id, input] as const);

for (const p of PARTS) {
  for (const k of ZOOMS) {
    test(`${p.name}: slider and drag change the input at zoom ${k}`, async ({ page }) => {
      await open(page);
      const id = (await place(page, p.name, 'e30'))!;
      expect(id).toBeTruthy();
      const art = page.locator(`[data-part="${id}"] [data-testid="${p.art}"]`);
      const slider = page.getByTestId('input-slider');
      const value = page.getByTestId('input-value');
      const centre = await frame(page, id, k);

      // Placement selects the part, so its inspector slider is there; the art shows the default.
      await expect(slider).toHaveAttribute('data-input', p.input);
      await expect(art).toHaveAttribute(p.attr, p.def.toFixed(2));

      for (const [v, text] of [[0, p.lo], [1, p.hi]] as const) {
        await slider.fill(String(v));
        await expect(art).toHaveAttribute(p.attr, v.toFixed(2));
        await expect(value).toHaveText(text);
        expect(await mockInput(page, id, p.input)).toBeCloseTo(v, 3);
      }
      await slider.fill('0.5');
      await expect(art).toHaveAttribute(p.attr, '0.50');
      await expect(value).toHaveText(p.mid);
      expect(await mockInput(page, id, p.input)).toBeCloseTo(0.5, 3);

      // Drag in the grab region of the body centre: 40 px to the right raises the value.
      await page.mouse.move(centre[0], centre[1]);
      await page.mouse.down();
      await page.mouse.move(centre[0] + 40, centre[1], { steps: 5 });
      await expect(page.getByTestId('input-tip')).toBeVisible();
      await page.mouse.up();
      const after = (await mockInput(page, id, p.input))!;
      expect(after, `${p.name} @${k} drag raised the value`).toBeGreaterThan(0.55);
      await expect(art).toHaveAttribute(p.attr, after.toFixed(2));
    });
  }
}

for (const theme of ['light', 'dark'] as const) {
  test(`sensors and pots at zoom 3, ${theme}`, async ({ page }) => {
    await open(page, theme);
    const ids: string[] = [];
    for (const [name, anchor] of [['ldr', 'e4'], ['ntc-10k', 'e10'], ['trimmer', 'e15'], ['slide-pot', 'e25']] as const) ids.push((await place(page, name, anchor))!);
    expect(ids.every(Boolean)).toBe(true);
    await page.evaluate(() => ((window as any).__pinboard.selection = null));
    // Zoom 3 around the middle of the group, then clip the shot to the four parts.
    const mid = await page.evaluate((list) => {
      const s = (window as any).__pinboard;
      const cs = (list as string[]).map((i) => s.geom(s.partById(i)).centre as [number, number]);
      return [(cs[0][0] + cs[3][0]) / 2, (cs[0][1] + cs[3][1]) / 2] as [number, number];
    }, ids);
    await page.getByRole('button', { name: 'Fit to view' }).click();
    await page.waitForTimeout(150);
    for (const [zoom, tag] of [[3, ''], [8, '-detail']] as const) {
      const v0 = await view(page);
      await zoomTo(page, [v0.ox + mid[0] * v0.k, v0.oy + mid[1] * v0.k], zoom);
      await page.mouse.move(5, 5);
      await page.waitForTimeout(250);
      const v = await view(page);
      const w = zoom === 3 ? 90 * 3 : 1200;
      await page.screenshot({
        path: `shots/sensors${tag}-${theme}.png`,
        clip: { x: Math.max(0, v.ox + mid[0] * v.k - w / 2), y: Math.max(0, v.oy + mid[1] * v.k - (zoom === 3 ? 120 : 240)), width: w, height: zoom === 3 ? 240 : 480 },
      });
    }
  });
}
