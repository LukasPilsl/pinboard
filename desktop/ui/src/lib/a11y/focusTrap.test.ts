import { describe, expect, it } from 'vitest';
import { nextFocusIndex } from './focusTrap';

describe('nextFocusIndex', () => {
  it('Tab moves forward and wraps from last to first', () => {
    expect(nextFocusIndex(4, 0, false)).toBe(1);
    expect(nextFocusIndex(4, 2, false)).toBe(3);
    expect(nextFocusIndex(4, 3, false)).toBe(0);
  });
  it('Shift+Tab moves back and wraps from first to last', () => {
    expect(nextFocusIndex(4, 2, true)).toBe(1);
    expect(nextFocusIndex(4, 0, true)).toBe(3);
  });
  it('focus outside the dialog enters at the first element, or the last on Shift+Tab', () => {
    expect(nextFocusIndex(4, -1, false)).toBe(0);
    expect(nextFocusIndex(4, -1, true)).toBe(3);
  });
  it('a single focusable stays on itself', () => {
    expect(nextFocusIndex(1, 0, false)).toBe(0);
    expect(nextFocusIndex(1, 0, true)).toBe(0);
  });
  it('no focusables gives -1', () => {
    expect(nextFocusIndex(0, -1, false)).toBe(-1);
  });
  it('cycling twelve Tabs over six elements never leaves the list', () => {
    let i = 0;
    for (let k = 0; k < 12; k++) {
      i = nextFocusIndex(6, i, false);
      expect(i).toBeGreaterThanOrEqual(0);
      expect(i).toBeLessThan(6);
    }
    expect(i).toBe(0);
  });
});
