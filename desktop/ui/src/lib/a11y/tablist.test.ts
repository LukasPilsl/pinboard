import { describe, expect, it } from 'vitest';
import { nextTabIndex } from './tablist';

describe('nextTabIndex', () => {
  it('moves right and wraps', () => {
    expect(nextTabIndex('ArrowRight', 0, 4)).toBe(1);
    expect(nextTabIndex('ArrowRight', 3, 4)).toBe(0);
  });
  it('moves left and wraps', () => {
    expect(nextTabIndex('ArrowLeft', 2, 4)).toBe(1);
    expect(nextTabIndex('ArrowLeft', 0, 4)).toBe(3);
  });
  it('Home and End jump to the ends', () => {
    expect(nextTabIndex('Home', 2, 4)).toBe(0);
    expect(nextTabIndex('End', 1, 4)).toBe(3);
  });
  it('ignores other keys and empty lists', () => {
    expect(nextTabIndex('Enter', 1, 4)).toBe(-1);
    expect(nextTabIndex('ArrowDown', 1, 4)).toBe(-1);
    expect(nextTabIndex('ArrowRight', 0, 0)).toBe(-1);
  });
  it('a single tab stays put', () => {
    expect(nextTabIndex('ArrowRight', 0, 1)).toBe(0);
  });
});
