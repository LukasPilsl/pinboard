import { expect, test, type Page } from '@playwright/test';
import { readFileSync, readdirSync } from 'node:fs';

// Budget: 90 s per test (default 30 s). Under machine load ~27 the rotary-encoder, seven-segment-anode and
// potentiometer knob cases exceeded 30 s; this is a load allowance, not a fix for slowness. Assertions are unchanged.
// Per-test durations: the list reporter prints each test's time (e.g. "✓ ... (12.3s)"). Measured on this file
// at load ~6 with the 5620 preview: hitbox + free-parts 65 tests passed in 7.4 min; typical hitbox case 7 to 9 s, slowest seven-segment-anode 11.7 s.
test.setTimeout(90_000);

// Every component in components/*: art bounds = hit box = footprint, pin targets sit on the drawn pins,
// clicks just outside do not select, and the interactive parts work at zoom 0.5, 1 and 3 (px per mm)
// for every rotation the app can place. Hit testing is geometric (store.geom), so the art is compared with it.
//
// Rules (data-driven, no per-part lists; a new component needs no edit here):
//  - Rotation: a rotation is tested in full when the app places the part at it. It is decided by the app's real
//    placement (store.addPart on every hole) and cross-checked against an independent grid oracle (pins on distinct
//    holes). A rotation the grid cannot hold must be refused: no hole accepts it and Rotate leaves the part unchanged
//    with the 'no room to rotate' message.
//  - Pin hover: a probe on a pin hits that pin; a probe radius+1 px outside it hits nothing or the nearest other pin
//    (the app picks the nearest pin within max(1.27 mm, 10 px)). Expectations come from the real pin positions.
const BASE = process.env.PB_BASE ?? `http://localhost:${process.env.PB_PORT ?? '4173'}`;
const names = readdirSync('../../components', { withFileTypes: true })
  .filter((d) => d.isDirectory())
  .map((d) => d.name);
// Mount mode from component.toml (`[component] mount`): breadboard (default), free (ground only) or any.
// breadboard parts are tested in holes, free parts on the ground, `any` parts both ways.
const mountOf = (n: string) => /^mount\s*=\s*"(\w+)"/m.exec(readFileSync(`../../components/${n}/component.toml`, 'utf8'))?.[1] ?? 'breadboard';
const placements = (n: string): ('bb' | 'ground')[] => (mountOf(n) === 'free' ? ['ground'] : mountOf(n) === 'any' ? ['bb', 'ground'] : ['bb']);
const ZOOMS = [0.5, 1, 3];
const ANCHORS = ['e30', 'f30', 'd30', 'g30', 'c30', 'h30', 'b30', 'i30'];

type P = [number, number];
/** One macrotask tick: Svelte has flushed its microtask updates and the canvas attributes are current. */
const settle = (page: Page) => page.evaluate(() => new Promise<void>((r) => setTimeout(r, 0)));

async function open(page: Page) {
  await page.addInitScript(() => {
    localStorage.setItem('pinboard.theme', 'light');
    (window as unknown as { __pinboardMock: unknown }).__pinboardMock = { program_mode_enabled: true };
  });
  await page.goto(BASE);
  await page.getByTestId('board-uno').click();
  await page.getByTestId('board-art').waitFor();
  // Ready = store loaded with defs, layouts and the board pins that the placement and hover probes need.
  await page.waitForFunction(() => {
    const s = (window as any).__pinboard;
    return !!s?.ready && s.boardPins.length > 0 && Object.keys(s.defs).length > 0 && Object.keys(s.layouts).length > 0;
  });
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

/** Independent oracle (grid arithmetic from the component def only): can every pin land on a distinct hole? */
const GRID_FITS = `(l, def, rot) => {
  const cells = new Set(l.holes.map((h) => h.x + ',' + h.y));
  const offs = def.pins.map((p) => {
    let x = Math.round((p.x_mm - def.pins[0].x_mm) / 2.54), y = Math.round((p.y_mm - def.pins[0].y_mm) / 2.54);
    for (let i = 0; i < rot; i++) [x, y] = [-y, x];
    return [x, y];
  });
  return l.holes.some((h) => {
    const at = offs.map(([dx, dy]) => (h.x + dx) + ',' + (h.y + dy));
    return new Set(at).size === at.length && at.every((c) => cells.has(c));
  });
}`;

/** Try `name` at `rot` on the preferred anchors, then on every hole of the first breadboard, through the real app path. */
const TRY_PLACE = `async (s, n, r, anchors) => {
  s.parts = [];
  const ids = [...anchors, ...s.layouts[s.bbs[0].preset].holes.map((h) => h.id)];
  for (const a of ids) {
    const p = await s.addPart(n, 0, a, r);
    if (p) return p.id;
  }
  return null;
}`;

/**
 * Place `name` with `rot` where the app allows it and return the part id, or null when the rotation cannot be placed.
 * The app's answer must agree with the grid oracle; null also asserts that Rotate refuses cleanly.
 */
async function place(page: Page, name: string, rot: number, where: 'bb' | 'ground' = 'bb'): Promise<string | null> {
  if (where === 'ground') {
    // Free-standing: the app's own rule (store.groundFree) must accept every rotation on empty ground, and adding places it.
    const g = await page.evaluate(
      ([n, r]) => {
        const s = (window as any).__pinboard;
        s.parts = [];
        const fits = s.groundFree(n, 25.4, 101.6, r) as boolean;
        const p = s.addGroundPart(n, 25.4, 101.6, r);
        return { fits, id: (p?.id ?? null) as string | null, grid: p ? [p.ground.x, p.ground.y].every((v: number) => Math.abs(v / 2.54 - Math.round(v / 2.54)) < 1e-9) : false };
      },
      [name, rot] as const,
    );
    expect(g.fits, `${name} rot ${rot}: free on empty ground`).toBe(true);
    expect(g.id, `${name} rot ${rot}: placed on the ground`).not.toBeNull();
    expect(g.grid, `${name} rot ${rot}: pin 0 on the 2.54 mm grid`).toBe(true);
    return g.id;
  }
  const r = await page.evaluate(
    async ([n, r, anchors, gridSrc, tryPlace]) => {
      const s = (window as any).__pinboard;
      const gridFits = (0, eval)(gridSrc as string);
      const tryP = (0, eval)(tryPlace as string);
      const fits = gridFits(s.layouts[s.bbs[0].preset], s.defs[n as string], r as number) as boolean;
      const id = (await tryP(s, n, r, anchors)) as string | null;
      let refusal: { rotated: boolean; unchanged: boolean; toast: string } | null = null;
      let prevPlaced = false;
      if (!id) {
        // Rotate from the previous rotation (when that rotation is placeable) must be refused with the 'no room' message.
        const prev = (await tryP(s, n, ((r as number) + 3) % 4, anchors)) as string | null;
        prevPlaced = prev !== null;
        if (prev) {
          const before = JSON.stringify(s.partById(prev));
          const rotated = s.rotatePart(prev) as boolean;
          refusal = { rotated, unchanged: JSON.stringify(s.partById(prev)) === before, toast: s.toasts[s.toasts.length - 1]?.text ?? '' };
        }
        s.parts = [];
      }
      return { id, fits, prevPlaced, refusal };
    },
    [name, rot, ANCHORS, GRID_FITS, TRY_PLACE] as const,
  );
  expect(r.id !== null, `${name} rot ${rot}: app placement agrees with the grid oracle`).toBe(r.fits);
  if (r.id === null) {
    if (r.prevPlaced) {
      // A predecessor exists: the refusal is always checked.
      expect(r.refusal, `${name} rot ${rot}: predecessor was placed, so Rotate was tried`).not.toBeNull();
      expect(r.refusal!.rotated, `${name} rot ${rot}: Rotate refuses`).toBe(false);
      expect(r.refusal!.unchanged, `${name} rot ${rot}: refused Rotate leaves the part unchanged`).toBe(true);
      expect(r.refusal!.toast, `${name} rot ${rot}: refusal message`).toContain('no room to rotate');
    } else {
      // No predecessor to rotate from: the app must not place the part at this rotation at any anchor or hole.
      expect(r.id, `${name} rot ${rot}: not placed at any anchor`).toBeNull();
    }
  }
  return r.id;
}
const mustPlace = async (page: Page, name: string, rot: number) => {
  const id = await place(page, name, rot);
  expect(id, `${name} rot ${rot} fits somewhere`).toBeTruthy();
  return id!;
};

const view = async (page: Page) => {
  const c = page.getByTestId('canvas');
  const b = (await c.boundingBox())!;
  return { ox: b.x + Number(await c.getAttribute('data-vx')), oy: b.y + Number(await c.getAttribute('data-vy')), k: Number(await c.getAttribute('data-zoom')), box: b };
};
const toScreen = async (page: Page, mm: P): Promise<P> => {
  const v = await view(page);
  return [v.ox + mm[0] * v.k, v.oy + mm[1] * v.k];
};
const scr = (v: { ox: number; oy: number; k: number }, mm: P): P => [v.ox + mm[0] * v.k, v.oy + mm[1] * v.k];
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
    await settle(page);
  }
}

/** Zoom to `k` around the part and return its screen frame. */
async function frame(page: Page, id: string, k: number) {
  await page.getByRole('button', { name: 'Fit to view' }).click();
  await settle(page);
  const g0 = await geom(page, id);
  await zoomTo(page, await toScreen(page, g0.centre), k);
  await settle(page);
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

for (const name of names)
  for (const where of placements(name)) {
  test(`${name}${where === 'ground' ? ' (on the ground)' : ''}: art, hit box and pins agree at every rotation and zoom`, async ({ page }) => {
    await open(page);
    for (const rot of [0, 1, 2, 3]) {
      const id = await place(page, name, rot, where);
      if (!id) {
        // Refused rotation: asserted in place(). Rotation 0 must always be placeable, or the part gets no frame tests.
        expect(rot, `${name} must place at rot 0`).not.toBe(0);
        continue;
      }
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

        // 2. Drawn pin dots are centred on the pin positions (one page round-trip for all dots).
        const dots = await page.evaluate(
          (pid) =>
            [...document.querySelectorAll<HTMLElement>(`[data-part="${pid}"] [data-testid="pin-dot"]`)].map((e) => {
              const r = e.getBoundingClientRect();
              return { pn: e.dataset.pin!, x: r.x + r.width / 2, y: r.y + r.height / 2 };
            }),
          id,
        );
        for (const d of dots) {
          const want = scr(f.v, [f.pin(d.pn).x, f.pin(d.pn).y]);
          expect(Math.abs(d.x - want[0]), `${tag} pin ${d.pn} x`).toBeLessThanOrEqual(1);
          expect(Math.abs(d.y - want[1]), `${tag} pin ${d.pn} y`).toBeLessThanOrEqual(1);
        }

        // 3. Pin hover target. The app picks the nearest pin within max(1.27 mm, 10 px). Probes step away from the
        //    part centre: on the pin (must hit it), 9 px out and radius+1 px out (expectation computed from the real
        //    pin positions: the nearest pin within the radius, or nothing). Nothing is skipped on dense rows.
        const radiusPx = Math.max(1.27 * f.v.k, 10);
        const pinPx = f.g.pins.map((q) => ({ name: q.name, at: scr(f.v, [q.x, q.y]) }));
        const expectedAt = (pt: P): (string | null)[] => {
          const d = pinPx.map((q) => ({ name: q.name, d: Math.hypot(q.at[0] - pt[0], q.at[1] - pt[1]) })).sort((u, w) => u.d - w.d);
          const ok: (string | null)[] = [];
          if (d[0].d <= radiusPx + 0.05) ok.push(d[0].name);
          if (d[0].d > radiusPx - 0.05) ok.push(null); // on the boundary either answer is fine
          if (d[1] && d[1].d - d[0].d < 0.05 && d[1].d <= radiusPx + 0.05) ok.push(d[1].name); // tie
          return ok;
        };
        for (const p of pinPx) {
          let dx = p.at[0] - f.c[0];
          let dy = p.at[1] - f.c[1];
          let n = Math.hypot(dx, dy);
          if (n < 1e-6) [dx, dy, n] = [1, 0, 1];
          for (const reach of [0, 9, radiusPx + 1]) {
            const pt: P = [p.at[0] + (dx / n) * reach, p.at[1] + (dy / n) * reach];
            await page.mouse.move(pt[0], pt[1]);
            const got = await page.evaluate(
              (pid) =>
                new Promise<string | null>((res) =>
                  setTimeout(() => res(document.querySelector<HTMLElement>(`[data-part="${pid}"] [data-testid="pin-hot"]`)?.dataset.pin ?? null), 0),
                ),
              id,
            );
            const want = reach === 0 ? [p.name] : expectedAt(pt);
            expect(want, `${tag} hover ${p.name} @${Math.round(reach)}px hit ${got}`).toContain(got);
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
    const id = await mustPlace(page, 'potentiometer', rot);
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
    const id = await mustPlace(page, 'pushbutton', rot);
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
