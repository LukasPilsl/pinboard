import { expect, test, type Page } from '@playwright/test';

// Keyboard focus rings. A real Tab walk (page.keyboard.press, never element.focus) over the Build-mode
// chrome, the multimeter fold-out and the mode tabs. Every stop must show the shared focus ring: a
// computed outline of at least 2 px in --accent (or an accent box-shadow). Search fields draw their
// ring on the wrapper (:has(input:focus-visible)), so the wrapper counts for them.
const BASE = process.env.PB_BASE ?? `http://localhost:${process.env.PB_PORT ?? '4173'}`;

async function boot(page: Page, theme: 'light' | 'dark') {
  await page.addInitScript((t) => {
    localStorage.setItem('pinboard.theme', t);
    (window as unknown as { __pinboardMock: unknown }).__pinboardMock = { program_mode_enabled: true };
  }, theme);
  await page.goto(BASE);
  await page.getByTestId('board-uno').click();
  await page.getByTestId('shell').waitFor();
  await page.getByTestId('menu-button').click();
  await page.getByText('Templates').first().hover();
  await page.getByTestId('menu-template-blink_classic').click();
  await expect(page.getByTestId('toast').first()).toContainText('Loaded Blink - press Run');
  await page.waitForFunction(() => (window as unknown as { __pinboard: { parts: unknown[] } }).__pinboard.parts.length === 2);
  // Run enables Pause and Stop; Undo and Redo stay as the template left them.
  await page.getByRole('button', { name: 'Run', exact: true }).click();
  await expect(page.getByRole('button', { name: 'Pause', exact: true })).toBeVisible();
}

type Stop = { name: string; ok: boolean; focusVisible: boolean; outline: string; shadow: string };

/** Tab from the top of the document until the walk wraps to its first stop. */
async function tabWalk(page: Page, max = 200): Promise<Stop[]> {
  const stops: Stop[] = [];
  await page.evaluate(() => (document.activeElement as HTMLElement | null)?.blur());
  let first: string | null = null;
  for (let i = 0; i < max; i++) {
    await page.keyboard.press('Tab');
    const s = await page.evaluate((): Stop | null => {
      const e = document.activeElement as HTMLElement | null;
      if (!e || e === document.body) return null;
      const probe = document.createElement('i');
      probe.style.color = 'var(--accent)';
      document.body.append(probe);
      const accent = getComputedStyle(probe).color;
      probe.remove();
      const ringOn = (el: Element) => {
        const cs = getComputedStyle(el);
        const outline = cs.outlineStyle !== 'none' && parseFloat(cs.outlineWidth) >= 2 && cs.outlineColor === accent;
        return outline || cs.boxShadow.includes(accent);
      };
      const wrapper = e.closest('.search');
      const name = (e.getAttribute('data-testid') || e.getAttribute('aria-label') || e.getAttribute('title') || e.textContent || '')
        .trim()
        .replace(/\s+/g, ' ')
        .slice(0, 48);
      const cs = getComputedStyle(e);
      return {
        name: `${e.tagName.toLowerCase()} ${name}`,
        ok: e.matches(':focus-visible') && (ringOn(e) || (!!wrapper && ringOn(wrapper))),
        focusVisible: e.matches(':focus-visible'),
        outline: `${cs.outlineStyle} ${cs.outlineWidth} ${cs.outlineColor}`,
        shadow: cs.boxShadow,
      };
    });
    if (!s) continue;
    if (first === null) first = s.name;
    else if (s.name === first) break;
    stops.push(s);
  }
  return stops;
}

for (const theme of ['light', 'dark'] as const) {
  test(`Build chrome: every Tab stop shows the focus ring (${theme})`, async ({ page }) => {
    await boot(page, theme);
    const stops = await tabWalk(page);
    expect(stops.length, 'Tab stops found').toBeGreaterThan(40);
    expect(stops.filter((s) => !s.ok).map((s) => `${s.name} [${s.outline}]`), 'stops without a visible focus ring').toEqual([]);
  });

  test(`multimeter fold-out and mode tabs show the focus ring (${theme})`, async ({ page }) => {
    await boot(page, theme);
    await page.getByTestId('instrument-multimeter').click();
    await page.getByTestId('instrument-flyout').waitFor();
    const stops = await tabWalk(page);
    for (const id of ['instrument-close', 'chip-plus', 'chip-minus']) {
      expect(stops.some((s) => s.name.includes(id)), `${id} is a Tab stop`).toBe(true);
    }
    expect(stops.filter((s) => !s.ok).map((s) => `${s.name} [${s.outline}]`), 'stops without a visible focus ring').toEqual([]);

    // non-selected mode tabs are reached with the arrow keys (roving tabindex); their ring must show too
    await page.getByRole('tab', { name: 'Build' }).focus();
    await page.keyboard.press('ArrowRight');
    const program = page.getByRole('tab', { name: 'Program' });
    await expect(program).toBeFocused();
    const ring = await program.evaluate((e) => {
      const probe = document.createElement('i');
      probe.style.color = 'var(--accent)';
      document.body.append(probe);
      const accent = getComputedStyle(probe).color;
      probe.remove();
      const cs = getComputedStyle(e);
      return { visible: e.matches(':focus-visible'), ok: cs.outlineStyle !== 'none' && parseFloat(cs.outlineWidth) >= 2 && cs.outlineColor === accent };
    });
    expect(ring).toEqual({ visible: true, ok: true });
  });
}

// The editor overlay (Editor.svelte, .editor.ring::after) is keyboard-only: a mouse click into Monaco
// must not draw it, a Tab into Monaco must.
async function editorRing(page: Page) {
  return page.getByTestId('editor').evaluate((e) => {
    const cs = getComputedStyle(e, '::after');
    return { width: cs.borderTopWidth, color: cs.borderTopColor };
  });
}

test('Program editor: a mouse click into the editor draws no focus ring', async ({ page }) => {
  await boot(page, 'light');
  await page.getByRole('tab', { name: 'Program' }).click();
  await page.getByTestId('program-mode').waitFor();
  const line = page.locator('[data-testid="editor"] .view-line').first();
  await line.waitFor();
  await line.click();
  await expect.poll(() => page.evaluate(() => !!document.querySelector('[data-testid="editor"]')?.contains(document.activeElement))).toBe(true);
  expect((await editorRing(page)).width).toBe('0px');
});

test('Program editor: Tab into the editor draws the focus ring', async ({ page }) => {
  await boot(page, 'light');
  await page.getByRole('tab', { name: 'Program' }).click();
  await page.getByTestId('program-mode').waitFor();
  await page.locator('[data-testid="editor"] .view-line').first().waitFor();
  await page.getByRole('tab', { name: 'Program' }).focus();
  let inside = false;
  for (let i = 0; i < 80 && !inside; i++) {
    await page.keyboard.press('Tab');
    inside = await page.evaluate(() => !!document.querySelector('[data-testid="editor"]')?.contains(document.activeElement));
  }
  expect(inside, 'Tab reaches the editor').toBe(true);
  const ring = await editorRing(page);
  expect(ring.width).toBe('2px');
  const accent = await page.evaluate(() => {
    const p = document.createElement('i');
    p.style.color = 'var(--accent)';
    document.body.append(p);
    const c = getComputedStyle(p).color;
    p.remove();
    return c;
  });
  expect(ring.color).toBe(accent);
});

// Tab into the editor (keyboard modality: ring on), then a real pointer gesture inside it must clear the ring.
async function tabIntoEditor(page: Page) {
  await page.getByRole('tab', { name: 'Program' }).click();
  await page.getByTestId('program-mode').waitFor();
  await page.locator('[data-testid="editor"] .view-line').first().waitFor();
  await page.getByRole('tab', { name: 'Program' }).focus();
  let inside = false;
  for (let i = 0; i < 80 && !inside; i++) {
    await page.keyboard.press('Tab');
    inside = await page.evaluate(() => !!document.querySelector('[data-testid="editor"]')?.contains(document.activeElement));
  }
  expect(inside, 'Tab reaches the editor').toBe(true);
  expect((await editorRing(page)).width).toBe('2px');
}

/** Bounding box of editor line n once Monaco has laid it out (rows are re-rendered, so poll rather than sleep). */
async function lineBox(page: Page, n: number) {
  const lines = page.locator('[data-testid="editor"] .view-line');
  await expect.poll(async () => await lines.count(), { message: `editor has more than ${n} lines` }).toBeGreaterThan(n);
  await expect(lines.nth(n)).toBeVisible();
  let box: { x: number; y: number; width: number; height: number } | null = null;
  await expect
    .poll(
      async () => {
        box = await lines.nth(n).boundingBox();
        return box !== null && box.width > 0 && box.height > 0;
      },
      { message: `editor line ${n} has a stable box` },
    )
    .toBe(true);
  return box!;
}

test('Program editor: a mouse click after a Tab clears the focus ring', async ({ page }) => {
  await boot(page, 'light');
  await tabIntoEditor(page);
  const b = await lineBox(page, 0);
  await page.mouse.click(b.x + b.width / 2, b.y + b.height / 2);
  expect((await editorRing(page)).width).toBe('0px');
});

test('Program editor: a mouse drag-select after a Tab clears the focus ring', async ({ page }) => {
  await boot(page, 'light');
  await tabIntoEditor(page);
  const first = await lineBox(page, 0);
  const second = await lineBox(page, 1);
  await page.mouse.move(first.x + 2, first.y + first.height / 2);
  await page.mouse.down();
  await page.mouse.move(second.x + second.width / 2, second.y + second.height / 2, { steps: 6 });
  await page.mouse.up();
  expect((await editorRing(page)).width).toBe('0px');
});
