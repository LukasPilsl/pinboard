import { expect, test, type Page } from '@playwright/test';

// K5 timing parts (browser mode, mock sim): servo horn follows the `angle` output, 74HC595 shows its
// outputs, HC-SR04 distance slider and encoder knob/button send the right inputs, pushbutton gets a
// bounce input. Screenshots in both themes at zoom 3 (device scale factor 4).
const BASE = process.env.PB_BASE ?? `http://localhost:${process.env.PB_PORT ?? '4173'}`;
const ANCHORS = ['e30', 'f30', 'd30', 'g30', 'c30', 'h30', 'b30', 'i30', 'e12', 'e6'];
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
async function place(page: Page, name: string, anchors = ANCHORS) {
  const id = await page.evaluate(
    async ([n, list]) => {
      const s = (window as any).__pinboard;
      for (const a of list as string[]) {
        const p = await s.addPart(n, 0, a, 0);
        if (p) return p.id as string;
      }
      return null;
    },
    [name, anchors] as const,
  );
  expect(id, `${name} fits somewhere`).toBeTruthy();
  return id!;
}
const view = async (page: Page) => {
  const c = page.getByTestId('canvas');
  const b = (await c.boundingBox())!;
  return { ox: b.x + Number(await c.getAttribute('data-vx')), oy: b.y + Number(await c.getAttribute('data-vy')), k: Number(await c.getAttribute('data-zoom')) };
};
const centre = (page: Page, id: string) =>
  page.evaluate((pid) => {
    const s = (window as any).__pinboard;
    return s.geom(s.partById(pid)).centre as P;
  }, id);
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
  return at();
}
const mockInput = (page: Page, id: string, input: string) => page.evaluate(([i, n]) => (window as any).__mockSim.inputs[i]?.[n] as number | undefined, [id, input] as const);
const setOutputs = (page: Page, o: Record<string, Record<string, number>>) => page.evaluate((out) => ((window as any).__mockSim.partOutputs = out), o);

test('servo: horn follows the angle output', async ({ page }) => {
  await open(page);
  const id = await place(page, 'servo');
  await run(page);
  const horn = page.locator(`[data-part="${id}"] [data-testid="servo-horn"]`);
  await expect(horn).toHaveAttribute('data-angle', '90.0');
  for (const a of [0, 45, 180]) {
    await setOutputs(page, { [id]: { angle: a, target: a, active: 1 } });
    await expect(horn).toHaveAttribute('data-angle', a.toFixed(1));
  }
  await setOutputs(page, { [id]: { angle: 135 } });
  await expect(horn).toHaveAttribute('transform', /^rotate\(-45 /);
});

test('74hc595: output markers follow the q outputs', async ({ page }) => {
  await open(page);
  const id = await place(page, '74hc595');
  await run(page);
  await expect(page.locator(`[data-part="${id}"] [data-testid="hc595-label"]`)).toBeVisible();
  await setOutputs(page, { [id]: { q0: 1, q3: 1, q7: 1 } });
  for (const q of ['q0', 'q3', 'q7']) await expect(page.locator(`[data-part="${id}"] [data-testid="hc595-${q}"]`)).toHaveAttribute('data-on', 'true');
  await expect(page.locator(`[data-part="${id}"] [data-testid="hc595-q1"]`)).toHaveCount(0);
});

test('hc-sr04: drag and inspector slider send distance_cm (2..400, default 50)', async ({ page }) => {
  await open(page);
  const id = await place(page, 'hc-sr04');
  const dist = page.locator(`[data-part="${id}"] [data-testid="sr04-distance"]`);
  await expect(dist).toHaveAttribute('data-distance', '50');
  const slider = page.getByTestId('input-slider');
  await expect(slider).toHaveAttribute('data-input', 'distance_cm');
  await slider.fill('300');
  await expect(dist).toHaveAttribute('data-distance', '300');
  expect(await mockInput(page, id, 'distance_cm')).toBe(300);
  await slider.fill('2');
  await expect(page.getByTestId('input-value')).toContainText('2 cm');
  const c = await zoomTo(page, id, 3);
  await page.mouse.move(c[0], c[1]);
  await page.mouse.down();
  await page.mouse.move(c[0] + 30, c[1], { steps: 5 });
  await page.mouse.up();
  const after = (await mockInput(page, id, 'distance_cm'))!;
  expect(after).toBeGreaterThan(50);
  await expect(dist).toHaveAttribute('data-distance', String(Math.round(after)));
});

test('rotary-encoder: drag turns the knob by whole detents, cap is the button', async ({ page }) => {
  await open(page);
  const id = await place(page, 'rotary-encoder');
  const knob = page.locator(`[data-part="${id}"] [data-testid="encoder-knob"]`);
  await expect(knob).toHaveAttribute('data-position', '50');
  await run(page);
  const c = await zoomTo(page, id, 3);
  // Drag from the knob ring (outside the cap) to the right: position rises.
  const x = c[0] + 4 * 3, y = c[1] + 1.4 * 3;
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x + 20, y, { steps: 5 });
  await page.mouse.up();
  const pos = (await mockInput(page, id, 'position'))!;
  expect(pos).toBeGreaterThan(50);
  await expect(knob).toHaveAttribute('data-position', String(Math.round(pos)));
  // The cap is a momentary button.
  const cap = page.locator(`[data-part="${id}"] [data-testid="encoder-cap"]`);
  const cc = await cap.boundingBox();
  await page.mouse.move(cc!.x + cc!.width / 2, cc!.y + cc!.height / 2);
  await page.mouse.down();
  await expect(cap).toHaveAttribute('data-pressed', 'true');
  expect(await mockInput(page, id, 'pressed')).toBe(1);
  await page.mouse.up();
  expect(await mockInput(page, id, 'pressed')).toBe(0);
});

test('pushbutton: bounce_ms input in the inspector, default off', async ({ page }) => {
  await open(page);
  const id = await place(page, 'pushbutton');
  const slider = page.getByTestId('input-slider');
  await expect(slider).toHaveAttribute('data-input', 'bounce_ms');
  await slider.fill('5');
  expect(await mockInput(page, id, 'bounce_ms')).toBe(5);
  await expect(page.getByTestId('input-value')).toContainText('5 ms');
});

for (const theme of ['light', 'dark'] as const) {
  test.describe(`screenshots ${theme}`, () => {
    test.use({ deviceScaleFactor: 4 });
    test(`timing parts at zoom 3, ${theme}`, async ({ page }) => {
      await open(page, theme);
      const ids: Record<string, string> = {};
      for (const [name, list] of [
        ['servo', ['e5']],
        ['74hc595', ['e20']],
        ['hc-sr04', ['e40']],
        ['rotary-encoder', ['e55']],
      ] as const) {
        ids[name] = await place(page, name, [...list, ...ANCHORS]);
      }
      await run(page);
      await setOutputs(page, { [ids['servo']]: { angle: 40, active: 1 }, [ids['74hc595']]: { q0: 1, q2: 1, q4: 1, q7: 1 }, [ids['hc-sr04']]: { echo: 1 } });
      await page.evaluate(() => ((window as any).__pinboard.selection = null));
      for (const name of Object.keys(ids)) {
        const c = await zoomTo(page, ids[name], 3);
        await page.mouse.move(5, 5);
        await page.waitForTimeout(250);
        const v = await view(page);
        const cm = await centre(page, ids[name]);
        await page.screenshot({ path: `shots/k5-${name}-${theme}.png`, clip: { x: Math.max(0, v.ox + cm[0] * v.k - 150), y: Math.max(0, v.oy + cm[1] * v.k - 110), width: 300, height: 220 } });
        void c;
      }
    });
  });
}

// Servo wired in lead order (gnd, vcc, signal on three adjacent holes): horn at two angles.
for (const theme of ['light', 'dark'] as const) {
  test.describe(`servo circuit ${theme}`, () => {
    test.use({ deviceScaleFactor: 4 });
    test(`servo wired to GND, 5V, D9 with the horn at 30 and 150 degrees, ${theme}`, async ({ page }) => {
      await open(page, theme);
      const id = await place(page, 'servo', ['e5']);
      await page.evaluate(() => {
        const s = (window as any).__pinboard;
        const bb = s.bbs[0].id;
        s.addWire({ kind: 'board', pin: 'GND' }, { kind: 'hole', bb, hole: 'a5' }, []);
        s.addWire({ kind: 'board', pin: '5V' }, { kind: 'hole', bb, hole: 'a6' }, []);
        s.addWire({ kind: 'board', pin: 'D9' }, { kind: 'hole', bb, hole: 'a7' }, []);
      });
      await run(page);
      await page.evaluate(() => ((window as any).__pinboard.selection = null));
      await zoomTo(page, id, 3);
      for (const angle of [30, 150]) {
        await setOutputs(page, { [id]: { angle, target: angle, active: 1 } });
        await expect(page.locator(`[data-part="${id}"] [data-testid="servo-horn"]`)).toHaveAttribute('data-angle', angle.toFixed(1));
        await page.mouse.move(5, 5);
        await page.waitForTimeout(250);
        const v = await view(page);
        const cm = await centre(page, id);
        await page.screenshot({ path: `shots/k5-servo-circuit-${angle}-${theme}.png`, clip: { x: Math.max(0, v.ox + cm[0] * v.k - 250), y: Math.max(0, v.oy + cm[1] * v.k - 200), width: 500, height: 400 } });
      }
    });
  });
}
