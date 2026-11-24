import { describe, expect, it, vi } from 'vitest';
import { registerCloseGuard } from './closeGuard';

function setup(s: { board: unknown; dirty: boolean }, unsaved = false) {
  let handler: any;
  const win = { onCloseRequested: vi.fn(async (h) => ((handler = h), () => {})), destroy: vi.fn(async () => {}) };
  const guard = vi.fn((then: () => void) => void then());
  registerCloseGuard(win, { ...s, guard } as any, () => unsaved);
  const e = { preventDefault: vi.fn() };
  return { win, guard, e, fire: () => handler(e) };
}

describe('close guard', () => {
  it('dirty circuit: prevents close and routes through guard, destroy only after it continues', async () => {
    const t = setup({ board: {}, dirty: true });
    await t.fire();
    expect(t.e.preventDefault).toHaveBeenCalled();
    expect(t.guard).toHaveBeenCalledWith(expect.any(Function), 'closing', true);
    expect(t.win.destroy).toHaveBeenCalledTimes(1);
  });
  it('unsaved sources also guard', async () => {
    const t = setup({ board: {}, dirty: false }, true);
    await t.fire();
    expect(t.e.preventDefault).toHaveBeenCalled();
  });
  it('clean or no project closes normally', async () => {
    for (const s of [{ board: {}, dirty: false }, { board: null, dirty: true }]) {
      const t = setup(s);
      await t.fire();
      expect(t.e.preventDefault).not.toHaveBeenCalled();
      expect(t.guard).not.toHaveBeenCalled();
    }
  });
});
