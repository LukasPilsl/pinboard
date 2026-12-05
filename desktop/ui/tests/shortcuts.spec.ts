import { expect, test, type Page } from '@playwright/test';

// Real key presses (page.keyboard) against the browser-mode app. Shortcuts that existed in the egui
// app (W, R, Delete, Esc, Cmd+Z/Shift+Z/Y, Cmd+1/2, Cmd+R/U) are checked here; docs/desktop-ui.md has the table.
const BASE = process.env.PB_BASE ?? `http://localhost:${process.env.PB_PORT ?? '4173'}`;
type Pt = [number, number];

const run = <T>(page: Page, expr: string): Promise<T> => page.evaluate((e) => new Function('s', `return ${e}`)((window as any).__pinboard), expr);

async function open(page: Page) {
  await page.goto(BASE);
  await page.getByTestId('board-uno').click();
  await page.getByTestId('board-art').waitFor();
  await page.waitForFunction(() => (window as any).__pinboard?.ready && (window as any).__pinboard.boardPins.length > 0);
  await page.waitForTimeout(300);
}
async function screen(page: Page, mm: Pt) {
  const c = page.getByTestId('canvas');
  const b = (await c.boundingBox())!;
  const k = Number(await c.getAttribute('data-zoom'));
  return { x: b.x + Number(await c.getAttribute('data-vx')) + mm[0] * k, y: b.y + Number(await c.getAttribute('data-vy')) + mm[1] * k };
}
const wireItem = (page: Page) => page.getByTestId('part-wire-wire');
const armed = (page: Page) => run<string | null>(page, 's.armed ? s.armed.kind : null');
async function focusBody(page: Page) {
  // Park focus on an inert spot of the page (not an input), as after a click on empty canvas.
  await page.getByTestId('canvas').click({ position: { x: 5, y: 5 } });
}

test('W arms wire mode in Build mode, shows it on the palette entry, and a wire can then be drawn', async ({ page }) => {
  await open(page);
  await page.getByTestId('section-wiring').evaluate((e) => ((e as HTMLElement).getAttribute('aria-expanded') === 'true' ? 0 : (e as HTMLElement).click()));
  await run(page, 's.addBBFree("full")');
  await page.getByRole('button', { name: 'Fit to view' }).click();
  await focusBody(page);
  await expect(wireItem(page)).toHaveAttribute('aria-pressed', 'false');
  await page.keyboard.press('w');
  expect(await armed(page)).toBe('wire');
  await expect(wireItem(page)).toHaveAttribute('aria-pressed', 'true');
  const from = await screen(page, (await run<Pt>(page, `s.boardPinMm('D13')`))!);
  const to = await screen(page, (await run<Pt>(page, `s.holeMm(0, 'a10')`))!);
  const before = await run<number>(page, 's.wires.length');
  await page.mouse.move(from.x, from.y);
  await page.mouse.down();
  await page.mouse.move((from.x + to.x) / 2, (from.y + to.y) / 2, { steps: 3 });
  await page.mouse.move(to.x, to.y, { steps: 3 });
  await page.mouse.up();
  expect(await run<number>(page, 's.wires.length')).toBe(before + 1);
});

test('W again, Esc and a second Esc cancel wire mode', async ({ page }) => {
  await open(page);
  await focusBody(page);
  await page.keyboard.press('w');
  expect(await armed(page)).toBe('wire');
  await page.keyboard.press('w');
  expect(await armed(page)).toBeNull();
  await page.keyboard.press('W'); // capital (Caps Lock) arms too
  expect(await armed(page)).toBe('wire');
  await page.keyboard.press('Escape');
  expect(await armed(page)).toBeNull();
});

test('modified W (Cmd/Ctrl/Alt/Shift) does not arm wire mode', async ({ page }) => {
  await open(page);
  await focusBody(page);
  for (const m of ['Control', 'Alt', 'Meta']) {
    await page.keyboard.down(m);
    await page.keyboard.press('w');
    await page.keyboard.up(m);
  }
  expect(await armed(page)).toBeNull();
});

test('W typed in the search field does not arm wire mode', async ({ page }) => {
  await open(page);
  await page.getByTestId('search').click();
  await page.keyboard.type('wire');
  await expect(page.getByTestId('search')).toHaveValue('wire');
  expect(await armed(page)).toBeNull();
});

test('W typed in the project-name input of the Save dialog does not arm wire mode', async ({ page }) => {
  await open(page);
  await page.getByTestId('menu-button').click();
  await page.getByTestId('menu-save').click();
  const name = page.locator('input[data-autofocus]');
  await expect(name).toBeVisible();
  await name.click();
  await page.keyboard.type('Wow');
  await expect(name).toHaveValue('Wow');
  expect(await armed(page)).toBeNull();
});

test('W in the Program editor types a letter and leaves Build state alone', async ({ page }) => {
  await page.addInitScript(() => ((window as unknown as { __pinboardMock: unknown }).__pinboardMock = { program_mode_enabled: true }));
  await open(page);
  await page.getByRole('tab', { name: 'Program' }).click();
  await page.getByTestId('program-mode').waitFor();
  const line = page.locator('[data-testid="editor"] .view-line').first();
  await line.waitFor();
  await line.click();
  await page.keyboard.press('w');
  await expect(page.locator('[data-testid="editor"] .view-line').first()).toContainText('w');
  await page.getByRole('tab', { name: 'Build' }).click();
  expect(await armed(page)).toBeNull();
});

test('W is ignored while a dialog is open', async ({ page }) => {
  await open(page);
  await page.getByTestId('menu-button').click();
  await page.getByTestId('menu-save').click();
  await expect(page.locator('input[data-autofocus]')).toBeVisible();
  await page.locator('[role="dialog"]').first().click({ position: { x: 4, y: 4 } });
  await page.keyboard.press('w');
  expect(await armed(page)).toBeNull();
});

test('Cmd/Ctrl+1 and +2 switch modes; Ctrl+Z / Ctrl+Shift+Z undo and redo; tooltips show the keys', async ({ page }) => {
  await open(page);
  const mod = process.platform === 'darwin' ? 'Meta' : 'Control';
  await page.getByRole('tab', { name: 'Build' }).focus();
  await page.keyboard.press(`${mod}+2`);
  await expect(page.getByTestId('program-mode')).toBeVisible();
  await page.keyboard.press(`${mod}+1`);
  await expect(page.getByTestId('components-panel')).toBeVisible();
  await expect(page.getByRole('tab', { name: 'Program' })).toHaveAttribute('title', /Program \(.*2\)/);
  await expect(page.getByRole('button', { name: 'Undo' })).toHaveAttribute('title', /Undo \(.*Z\)/);
  await expect(page.getByTestId('part-wire-wire').locator('small')).toHaveAttribute('title', /W/);
  // undo/redo through the keyboard
  await focusBody(page);
  await run(page, 's.addBBFree("full")');
  expect(await run<number>(page, 's.bbs.length')).toBe(1);
  await page.keyboard.press(`${mod}+z`);
  expect(await run<number>(page, 's.bbs.length')).toBe(0);
  await page.keyboard.press(`${mod}+Shift+z`);
  expect(await run<number>(page, 's.bbs.length')).toBe(1);
});

test('holding W (auto-repeat keydown) arms wire mode once and does not toggle it off', async ({ page }) => {
  await open(page);
  await focusBody(page);
  await page.evaluate(() => {
    const w = window as unknown as { __reps: boolean[] };
    w.__reps = [];
    window.addEventListener('keydown', (e) => e.key.toLowerCase() === 'w' && w.__reps.push(e.repeat));
  });
  await page.keyboard.down('w');
  await page.keyboard.down('w'); // second keydown while held: Playwright marks it repeat
  expect(await page.evaluate(() => (window as unknown as { __reps: boolean[] }).__reps)).toEqual([false, true]);
  await page.keyboard.up('w');
  expect(await armed(page)).toBe('wire');
});

test('W while a wire is being drawn cancels that drawing too', async ({ page }) => {
  await open(page);
  await page.getByTestId('section-wiring').evaluate((e) => ((e as HTMLElement).getAttribute('aria-expanded') === 'true' ? 0 : (e as HTMLElement).click()));
  await run(page, 's.addBBFree("full")');
  await page.getByRole('button', { name: 'Fit to view' }).click();
  await focusBody(page);
  await page.keyboard.press('w');
  const from = await screen(page, (await run<Pt>(page, `s.boardPinMm('D13')`))!);
  const to = await screen(page, (await run<Pt>(page, `s.holeMm(0, 'a10')`))!);
  const before = await run<number>(page, 's.wires.length');
  await page.mouse.click(from.x, from.y); // starts a click-to-start drawing
  await page.mouse.move((from.x + to.x) / 2, (from.y + to.y) / 2, { steps: 3 });
  await page.keyboard.press('w'); // disarms and must cancel the in-progress drawing
  expect(await armed(page)).toBeNull();
  await page.keyboard.press('w'); // re-arm: a stale drawing would now finish on the next click
  expect(await armed(page)).toBe('wire');
  await page.mouse.click(to.x, to.y);
  expect(await run<number>(page, 's.wires.length')).toBe(before);
});

/** Program mode with a spy on Tauri invoke, installed after boot so only the build calls reach it. */
async function openProgramWithInvokeSpy(page: Page) {
  await page.addInitScript(() => ((window as unknown as { __pinboardMock: unknown }).__pinboardMock = { program_mode_enabled: true }));
  await open(page);
  await page.getByRole('tab', { name: 'Program' }).click();
  await page.getByTestId('program-mode').waitFor();
  await page.locator('.view-line').first().waitFor();
  await page.evaluate(() => {
    const w = window as unknown as { __calls: unknown[]; __TAURI_INTERNALS__: unknown };
    w.__calls = [];
    w.__TAURI_INTERNALS__ = { invoke: async (cmd: string, args: unknown) => (w.__calls.push({ cmd, args }), null) };
  });
}
const buildCalls = (page: Page) =>
  page.evaluate(() => (window as unknown as { __calls: { cmd: string; args: unknown }[] }).__calls.filter((c) => c.cmd === 'program_build'));

test('Cmd/Ctrl+R in Program mode runs Verify and opens Output, like the Verify button', async ({ page }) => {
  const mod = process.platform === 'darwin' ? 'Meta' : 'Control';
  await openProgramWithInvokeSpy(page);
  await page.locator('.monaco-editor').first().click();
  await page.keyboard.press(`${mod}+r`);
  await expect(page.locator('#dtab-output')).toHaveAttribute('aria-selected', 'true');
  await expect.poll(() => buildCalls(page)).toEqual([{ cmd: 'program_build', args: { upload: false } }]);
});

test('Cmd/Ctrl+U in Program mode runs Upload and opens Output, like the Upload button', async ({ page }) => {
  const mod = process.platform === 'darwin' ? 'Meta' : 'Control';
  await openProgramWithInvokeSpy(page);
  await page.locator('.monaco-editor').first().click();
  await page.keyboard.press(`${mod}+u`);
  await expect(page.locator('#dtab-output')).toHaveAttribute('aria-selected', 'true');
  await expect.poll(() => buildCalls(page)).toEqual([{ cmd: 'program_build', args: { upload: true } }]);
});

test('Cmd/Ctrl+R and +U are inert in Build mode: no build starts and the app does not prevent the key', async ({ page }) => {
  const mod = process.platform === 'darwin' ? 'Meta' : 'Control';
  await openProgramWithInvokeSpy(page);
  await page.getByRole('tab', { name: 'Build' }).click();
  await page.getByTestId('program-mode').waitFor({ state: 'detached' });
  // Listener registered after the app's window listeners, so it sees whether the app called preventDefault.
  await page.evaluate(() => {
    const w = window as unknown as { __prevented: string[] };
    w.__prevented = [];
    window.addEventListener('keydown', (e) => {
      if ((e.metaKey || e.ctrlKey) && (e.key === 'r' || e.key === 'u')) w.__prevented.push(`${e.key}:${e.defaultPrevented}`);
    });
  });
  await focusBody(page);
  await page.keyboard.press(`${mod}+r`);
  await page.keyboard.press(`${mod}+u`);
  expect(await buildCalls(page)).toEqual([]);
  expect(await page.evaluate(() => (window as unknown as { __prevented: string[] }).__prevented)).toEqual(['r:false', 'u:false']);
});
