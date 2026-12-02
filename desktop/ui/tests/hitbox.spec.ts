import { expect, test, type Page } from '@playwright/test';
import { readdirSync } from 'node:fs';

// Every component in components/*: art bounds = hit box = footprint, pin targets sit on the drawn pins,
// clicks just outside do not select, and the interactive parts work at zoom 0.5, 1 and 3 (px per mm)
// for all four rotations. Hit testing is geometric (store.geom), so the art is compared with it.
const BASE = process.env.PB_BASE ?? `http://localhost:${process.env.PB_PORT ?? '4173'}`;
const names = readdirSync('../../components', { withFileTypes: true })
  .filter((d) => d.isDirectory())
  .map((d) => d.name);
const ZOOMS = [0.5, 1, 3];
const ANCHORS = ['e30', 'f30', 'd30', 'g30', 'c30', 'h30', 'b30', 'i30'];

type P = [number, number];
const sleep = (page: Page, ms: number) => page.waitForTimeout(ms);

async function open(page: Page) {
  await page.addInitScript(() => {
    localStorage.setItem('pinboard.theme', 'light');
    (window as unknown as { __pinboardMock: unknown }).__pinboardMock = { program_mode_enabled: true };
  });
  await page.goto(BASE);
  await page.getByTestId('board-uno').click();
  await page.getByTestId('board-art').waitFor();
  await page.waitForFunction(() => (window as any).__pinboard?.ready && (window as any).__pinboard.boardPins.length > 0);
  await sleep(page, 300);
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

/** Place `name` with `rot` on the first anchor that fits; returns the part id. */
async function place(page: Page, name: string, rot: number) {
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
  expect(id, `${name} rot ${rot} fits somewhere`).toBeTruthy();
  return id!;
}

const view = async (page: Page) => {
  const c = page.getByTestId('canvas');
  const b = (await c.boundingBox())!;
  return { ox: b.x + Number(await c.getAttribute('data-vx')), oy: b.y + Number(await c.getAttribute('data-vy')), k: Number(await c.getAttribute('data-zoom')), box: b };
};
const toScreen = async (page: Page, mm: P): Promise<P> => {
  const v = await view(page);
  return [v.ox + mm[0] * v.k, v.oy + mm[1] * v.k];
};
const geom = (page: Page, id: string) =>
  page.evaluate((pid) => {
    const s = (window as any).__pinboard;
    const g = s.geom(s.partById(pid));
    return { centre: g.centre as P, half: g.half as P, pins: g.pins as { name: string; x: number; y: number }[] };
  }, id);

async function zoomTo(page: Page, at: P, target: number) {
  const zoom = async () => Number(await page.getByTestId('canvas').getAttribute('data-zoom'));
  await page.mouse.move(at[0], at[1]);
  for (let i = 0; i < 60 && Math.abs(Math.log((await zoom()) / target)) > 0.03; i++) {
    const f = Math.log(target / (await zoom()));
    await page.mouse.wheel(0, -Math.max(-400, Math.min(400, f / 0.0018)));
    await sleep(page, 30);
  }
}

/** Zoom to `k` around the part and return its screen frame. */
async function frame(page: Page, id: string, k: number) {
  await page.getByRole('button', { name: 'Fit to view' }).click();
  await sleep(page, 150);
  const g0 = await geom(page, id);
  await zoomTo(page, await toScreen(page, g0.centre), k);
  await sleep(page, 100);
  const g = await geom(page, id);
  const v = await view(page);
  const c = await toScreen(page, g.centre);
  const hx = g.half[0] * v.k;
  const hy = g.half[1] * v.k;
  return { g, v, c, hx, hy, pin: (name: string) => g.pins.find((p) => p.name === name)! };
}

const selKind = (page: Page) => page.evaluate(() => (window as any).__pinboard.selection?.kind ?? null);
const clearSel = (page: Page) => page.evaluate(() => ((window as any).__pinboard.selection = null));
async function click(page: Page, p: P) {
  await page.mouse.move(p[0], p[1]);
  await page.mouse.down();
  await page.mouse.up();
}

for (const name of names) {
  test(`${name}: art, hit box and pins agree at every rotation and zoom`, async ({ page }) => {
    await open(page);
    for (const rot of [0, 1, 2, 3]) {
      const id = await place(page, name, rot);
      for (const k of ZOOMS) {
        const f = await frame(page, id, k);
        const tag = `${name} rot ${rot} zoom ${k}`;
        expect(Math.abs(f.v.k - k) / k, tag).toBeLessThan(0.05);

        // 1. Drawn art bounds equal the hit box (tolerance 1 px).
        const art = await page.locator(`[data-part="${id}"] [data-testid="part-art"]`).evaluate((e) => {
          const r = e.getBoundingClientRect();
          return { x0: r.left, y0: r.top, x1: r.right, y1: r.bottom };
        });
        const tol = 1;
        expect(Math.abs(art.x0 - (f.c[0] - f.hx)), `${tag} art left`).toBeLessThanOrEqual(tol);
        expect(Math.abs(art.x1 - (f.c[0] + f.hx)), `${tag} art right`).toBeLessThanOrEqual(tol);
        expect(Math.abs(art.y0 - (f.c[1] - f.hy)), `${tag} art top`).toBeLessThanOrEqual(tol);
        expect(Math.abs(art.y1 - (f.c[1] + f.hy)), `${tag} art bottom`).toBeLessThanOrEqual(tol);

        // 2. Drawn pin dots are centred on the pin positions.
        for (const d of await page.locator(`[data-part="${id}"] [data-testid="pin-dot"]`).all()) {
          const pn = (await d.getAttribute('data-pin'))!;
          const b = (await d.boundingBox())!;
          const want = await toScreen(page, [f.pin(pn).x, f.pin(pn).y]);
          expect(Math.abs(b.x + b.width / 2 - want[0]), `${tag} pin ${pn} x`).toBeLessThanOrEqual(1);
          expect(Math.abs(b.y + b.height / 2 - want[1]), `${tag} pin ${pn} y`).toBeLessThanOrEqual(1);
        }

        // 3. Pin hover target: centre and 9 px away both resolve to the nearest pin (>= 10 px reach).
        for (const p of f.g.pins) {
          const at = await toScreen(page, [p.x, p.y]);
          // Step away from the part centre so the point cannot be nearer another pin.
          const dx = at[0] - f.c[0];
          const dy = at[1] - f.c[1];
          const n = Math.hypot(dx, dy) || 1;
          for (const reach of [0, 9]) {
            await page.mouse.move(at[0] + (dx / n) * reach, at[1] + (dy / n) * reach);
            await page.mouse.move(at[0] + (dx / n) * reach + 0.01, at[1] + (dy / n) * reach);
            const hot = page.locator(`[data-part="${id}"] [data-testid="pin-hot"]`);
            if (reach === 0 || f.g.pins.length === 1 || k >= 1) await expect(hot, `${tag} hover ${p.name} @${reach}px`).toHaveAttribute('data-pin', p.name);
          }
        }

        // 4. Just inside each edge selects the part; 6 px outside does not.
        const inset = Math.min(1.5, 0.3 * Math.min(f.hx, f.hy) * 2);
        const edge: P[] = [
          [f.c[0] + f.hx - inset, f.c[1]],
          [f.c[0] - f.hx + inset, f.c[1]],
          [f.c[0], f.c[1] + f.hy - inset],
          [f.c[0], f.c[1] - f.hy + inset],
        ];
        for (const p of edge) {
          await clearSel(page);
          await click(page, p);
          expect(await selKind(page), `${tag} inside ${p}`).toBe('part');
        }
        const out: P[] = [
          [f.c[0] + f.hx + 6, f.c[1]],
          [f.c[0] - f.hx - 6, f.c[1]],
          [f.c[0], f.c[1] + f.hy + 6],
          [f.c[0], f.c[1] - f.hy - 6],
        ];
        for (const p of out) {
          await clearSel(page);
          await click(page, p);
          expect(await selKind(page), `${tag} outside ${p}`).not.toBe('part');
        }
        // The element under the body centre belongs to this part (art is really there).
        if (k >= 1) {
          await page.mouse.move(f.c[0], f.c[1]);
          const owner = await page.evaluate(([x, y]) => (document.elementFromPoint(x, y)?.closest('[data-part]') as HTMLElement | null)?.dataset.part ?? null, f.c);
          expect(owner, `${tag} elementFromPoint at centre`).toBe(id);
        }
      }
    }
  });
}

test('potentiometer: knob ring turns the knob, rest of the body moves the part, at every zoom and rotation', async ({ page }) => {
  await open(page);
  for (const rot of [0, 1, 2, 3]) {
    const id = await place(page, 'potentiometer', rot);
    for (const k of ZOOMS) {
      const f = await frame(page, id, k);
      const R = 3.3 * f.v.k;
      const tag = `pot rot ${rot} zoom ${k}`;
      const knob = page.locator(`[data-part="${id}"] [data-testid="pot-knob"]`);
      // The drawn knob ring is the grab region.
      const ring = (await page.locator(`[data-part="${id}"] [data-testid="pot-knob-ring"]`).boundingBox())!;
      expect(Math.abs(ring.x + ring.width / 2 - f.c[0]), `${tag} ring x`).toBeLessThanOrEqual(1);
      expect(Math.abs(ring.y + ring.height / 2 - f.c[1]), `${tag} ring y`).toBeLessThanOrEqual(1);
      expect(Math.abs(ring.width / 2 - R), `${tag} ring r`).toBeLessThanOrEqual(1);

      // Inside the ring: dragging changes the wiper.
      const before = await knob.getAttribute('data-knob');
      await page.mouse.move(f.c[0] + 0.5 * R, f.c[1]);
      await page.mouse.down();
      await page.mouse.move(f.c[0] + 0.5 * R + (Number(before) > 0.5 ? -30 : 30), f.c[1], { steps: 5 });
      await page.mouse.up();
      expect(await knob.getAttribute('data-knob'), `${tag} wiper changed`).not.toBe(before);
      const after = await knob.getAttribute('data-knob');

      // Outside the ring but on the body: the knob stays, the part is selected.
      await clearSel(page);
      await page.mouse.move(f.c[0] + 1.25 * R, f.c[1]);
      await page.mouse.down();
      await page.mouse.up();
      expect(await knob.getAttribute('data-knob'), `${tag} wiper unchanged`).toBe(after);
      expect(await selKind(page), `${tag} body selects`).toBe('part');
    }
  }
});

test('pushbutton: press and release while running, at every zoom and rotation', async ({ page }) => {
  await open(page);
  await page.getByRole('button', { name: 'Run', exact: true }).click();
  await page.getByRole('button', { name: 'Stop' }).waitFor();
  for (const rot of [0, 1, 2, 3]) {
    const id = await place(page, 'pushbutton', rot);
    for (const k of ZOOMS) {
      const f = await frame(page, id, k);
      const tag = `button rot ${rot} zoom ${k}`;
      const part = page.locator(`[data-part="${id}"]`);
      // Inside the body (near an edge) presses; outside does not.
      const near: P = [f.c[0] + f.hx - Math.min(1.5, f.hx / 2), f.c[1]];
      await page.mouse.move(near[0], near[1]);
      await page.mouse.down();
      await expect(part, `${tag} pressed`).toHaveAttribute('data-pressed', 'true');
      await page.mouse.up();
      await expect(part, `${tag} released`).toHaveAttribute('data-pressed', 'false');
      await page.mouse.move(f.c[0] + f.hx + 6, f.c[1]);
      await page.mouse.down();
      await expect(part, `${tag} not pressed outside`).toHaveAttribute('data-pressed', 'false');
      await page.mouse.up();
    }
  }
});
