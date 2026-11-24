import { describe, expect, it } from 'vitest';
import { e12Values, fmtOhm } from './units';

describe('units', () => {
  it('formats ohms', () => {
    expect(fmtOhm(220)).toBe('220');
    expect(fmtOhm(4700)).toBe('4.7k');
    expect(fmtOhm(1e6)).toBe('1M');
    expect(fmtOhm(10_000)).toBe('10k');
  });
  it('E12 list is sorted and clean', () => {
    const v = e12Values();
    expect(v.every((x, i) => i === 0 || v[i - 1] < x)).toBe(true);
    expect(v).toContain(220);
    expect(v).toContain(4700);
    expect(v).toContain(10_000);
    expect(v[0]).toBe(10);
    expect(v.at(-1)).toBe(8_200_000);
  });
});
