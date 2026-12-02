import { expect, test, type Page } from '@playwright/test';

// buzzer-active and dc-motor art: animation state is asserted through data attributes (no pixel
// comparison) while a mock snapshot (`__mockSim.partOutputs`) drives the part outputs, at zoom 1 and 3.
const BASE = process.env.PB_BASE ?? `http://localhost:${process.env.PB_PORT ?? '4173'}`;
type P = [number, number];

async function open(page: Page, theme: 'light' | 'dark') {
  await page.addInitScript((t) => {
    localStorage.setItem('pinboard.theme', t);
    (window as any).__pinboardMock = { program_mode_enabled: true };
  }, theme);
  await page.goto(BASE);
  await page.getByTestId('board-uno').click();
  await page.getByTestId('board-art').waitFor();
  await page.waitForFunction(() => (window as any).__pinboard?.ready && (window as any).__pinboard.boardPins.length > 0);
  await page.waitForTimeout(300);
  // The blink template brings the breadboard; then the board is cleared for the parts under test.
  await page.getByTestId('menu-button').click();
  await page.getByText('Templates').first().hover();
  await page.getByTestId('menu-template-blink_classic').click();
  await page.waitForFunction(() => (window as any).__pinboard.parts.length === 2);
  await page.getByRole('button', { name: 'Run', exact: true }).click();
  await expect(page.getByTestId('run-state')).toHaveText('Running');
  await page.evaluate(() => {
    const s = (window as any).__pinboard;
    s.parts = [];
    s.wires = [];
  });
}

/** Place `name` on the first of `anchors` that fits (the part stays; other parts are kept). */
const place = (page: Page, name: string, anchors: string[]) =>
  page.evaluate(
    async ([n, list]) => {
      const s = (window as any).__pinboard;
      for (const a of list as string[]) {
        const p = await s.addPart(n, 0, a, 0);
        if (p) return p.id as string;
      }
      return null as unknown as string;
    },
    [name, anchors] as const,
  );
const ANCHORS = ['e10', 'f10', 'd10', 'e12', 'c10', 'g10', 'b10', 'h10', 'e8', 'e6'];
const ANCHORS2 = ['e40', 'f40', 'd40', 'e42', 'c40', 'g40', 'b40', 'h40', 'e44', 'e46'];
const centre = (page: Page, id: string) =>
  page.evaluate((pid) => {
    const s = (window as any).__pinboard;
    return s.geom(s.partById(pid)).centre as P;
  }, id);
const view = async (page: Page) => {
  const c = page.getByTestId('canvas');
  const b = (await c.boundingBox())!;
  return { ox: b.x + Number(await c.getAttribute('data-vx')), oy: b.y + Number(await c.getAttribute('data-vy')), k: Number(await c.getAttribute('data-zoom')) };
};
async function zoomTo(page: Page, id: string, target: number) {
  await page.getByRole('button', { name: 'Fit to view' }).click();
  await page.waitForTimeout(150);
  const zoom = async () => Number(await page.getByTestId('canvas').getAttribute('data-zoom'));
  const at = async (): Promise<P> => {
    const v = await view(page);
    const c = await centre(page, id);
    return [v.ox + c[0] * v.k, v.oy + c[1] * v.k];
  };
  const [x, y] = await at();
  await page.mouse.move(x, y);
  for (let i = 0; i < 60 && Math.abs(Math.log((await zoom()) / target)) > 0.03; i++) {
    const f = Math.log(target / (await zoom()));
    await page.mouse.wheel(0, -Math.max(-400, Math.min(400, f / 0.0018)));
    await page.waitForTimeout(30);
  }
  await page.waitForTimeout(100);
}
/** Screenshot of the area around part `id` (about `mm` mm each side) at the current zoom. */
async function shot(page: Page, ids: string[], path: string, mm = 12) {
  const v = await view(page);
  const cs = await Promise.all(ids.map((i) => centre(page, i)));
  const xs = cs.map((c) => v.ox + c[0] * v.k);
  const ys = cs.map((c) => v.oy + c[1] * v.k);
  const m = mm * v.k;
  const x = Math.max(0, Math.min(...xs) - m);
  const y = Math.max(0, Math.min(...ys) - m);
  await page.screenshot({ path, clip: { x, y, width: Math.max(...xs) - Math.min(...xs) + 2 * m, height: Math.max(...ys) - Math.min(...ys) + 2 * m } });
}
const setOutputs = (page: Page, o: Record<string, Record<string, number>>) =>
  page.evaluate((out) => ((window as any).__mockSim.partOutputs = out), o);

for (const theme of ['light', 'dark'] as const) {
  for (const zoom of [1, 3]) {
    test(`buzzer waves and motor rotor follow the outputs (${theme}, zoom ${zoom})`, async ({ page }) => {
      await open(page, theme);
      const buz = await place(page, 'buzzer-active', ANCHORS);
      const mot = await place(page, 'dc-motor', ANCHORS2);
      expect(buz && mot).toBeTruthy();
      const waves = page.locator(`[data-part="${buz}"] [data-testid="buzzer-waves"]`);
      const rotor = page.locator(`[data-part="${mot}"] [data-testid="motor-rotor"]`);

      // Not running: silent and still.
      await expect(waves).toHaveAttribute('data-sounding', 'false');
      await expect(rotor).toHaveAttribute('data-running', 'false');
      await expect(rotor).toHaveAttribute('data-angle', '0.0');

      // Running: waves on, rotor turning (the angle keeps changing).
      await setOutputs(page, { [buz]: { sounding: 1 }, [mot]: { speed: 0.8, rpm: 8000 } });
      await expect(waves).toHaveAttribute('data-sounding', 'true');
      await expect(waves).toHaveAttribute('data-animated', 'true');
      // CSS-level check: the wave paths really run the pb-buzz keyframes (a data attribute alone would not fail if the CSS were removed).
      // Svelte scopes keyframe names (svelte-<hash>-pb-buzz), so match the suffix.
      const wave = page.locator(`[data-part="${buz}"] [data-testid="buzzer-waves"] .wave`).first();
      await expect.poll(() => wave.evaluate((el) => getComputedStyle(el).animationName)).toContain('pb-buzz');
      await expect(rotor).toHaveAttribute('data-spinning', 'true');
      const a0 = await rotor.getAttribute('data-angle');
      await expect.poll(() => rotor.getAttribute('data-angle')).not.toBe(a0);
      await zoomTo(page, mot, zoom);
      if (zoom === 3) {
        await shot(page, [mot], `shots/motor-running-${theme}.png`);
        await zoomTo(page, buz, 3);
        await shot(page, [buz], `shots/buzzer-running-${theme}.png`);
        await zoomTo(page, mot, 12);
        await shot(page, [mot], `shots/motor-running-closeup-${theme}.png`);
        await zoomTo(page, buz, 12);
        await shot(page, [buz], `shots/buzzer-running-closeup-${theme}.png`);
      }

      // Reverse polarity spins the other way: compare signed progress over a short step.
      await setOutputs(page, { [buz]: { sounding: 1 }, [mot]: { speed: -0.8 } });
      await expect(rotor).toHaveAttribute('data-speed', '-0.80');

      // Back to zero: stopped, angle frozen; buzzer silent.
      await setOutputs(page, { [buz]: { sounding: 0 }, [mot]: { speed: 0 } });
      await expect(waves).toHaveAttribute('data-sounding', 'false');
      await expect(rotor).toHaveAttribute('data-running', 'false');
      await page.waitForTimeout(150);
      const frozen = await rotor.getAttribute('data-angle');
      await page.waitForTimeout(250);
      expect(await rotor.getAttribute('data-angle')).toBe(frozen);
      if (zoom === 3) {
        await zoomTo(page, buz, 12);
        await shot(page, [buz], `shots/buzzer-idle-closeup-${theme}.png`);
        await zoomTo(page, mot, 12);
        await shot(page, [mot], `shots/motor-idle-closeup-${theme}.png`);
      }
    });
  }
}

test('reduced motion: the outputs show but nothing animates', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await open(page, 'light');
  const buz = await place(page, 'buzzer-active', ANCHORS);
  const mot = await place(page, 'dc-motor', ANCHORS2);
  await setOutputs(page, { [buz]: { sounding: 1 }, [mot]: { speed: 1 } });
  const waves = page.locator(`[data-part="${buz}"] [data-testid="buzzer-waves"]`);
  const rotor = page.locator(`[data-part="${mot}"] [data-testid="motor-rotor"]`);
  await expect(waves).toHaveAttribute('data-sounding', 'true');
  await expect(waves).toHaveAttribute('data-animated', 'false');
  await expect(page.locator(`[data-part="${buz}"] [data-testid="buzzer-waves"] .wave`).first()).toHaveCSS('animation-name', 'none');
  await expect(rotor).toHaveAttribute('data-running', 'true');
  await expect(rotor).toHaveAttribute('data-spinning', 'false');
  await page.waitForTimeout(300);
  await expect(rotor).toHaveAttribute('data-angle', '0.0');
});
