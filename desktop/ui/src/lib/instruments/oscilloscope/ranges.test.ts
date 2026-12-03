import { describe, expect, it } from 'vitest';
import { DEFAULT_TIME_DIV, DEFAULT_VOLT_DIV, formatHz, formatTime, formatV, formatVdiv, stepSeq, TIME_DIVS, VOLT_DIVS } from './ranges';

describe('1-2-5 sequences', () => {
  it('time/div runs 1 us to 5 s', () => {
    expect(TIME_DIVS[0]).toBe(1e-6);
    expect(TIME_DIVS[TIME_DIVS.length - 1]).toBe(5);
    expect(TIME_DIVS.slice(0, 7)).toEqual([1e-6, 2e-6, 5e-6, 1e-5, 2e-5, 5e-5, 1e-4]);
    expect(TIME_DIVS).toHaveLength(21);
  });
  it('volts/div runs 10 mV to 5 V', () => {
    expect(VOLT_DIVS).toEqual([0.01, 0.02, 0.05, 0.1, 0.2, 0.5, 1, 2, 5]);
  });
  it('are strictly ascending and every entry is 1, 2 or 5 times a power of ten', () => {
    for (const seq of [TIME_DIVS, VOLT_DIVS]) {
      seq.forEach((v, i) => {
        if (i) expect(v).toBeGreaterThan(seq[i - 1]);
        expect(['1', '2', '5']).toContain(v.toExponential().charAt(0));
      });
    }
  });
  it('defaults are on the sequences: 5 ms and 1 V', () => {
    expect(TIME_DIVS).toContain(DEFAULT_TIME_DIV);
    expect(VOLT_DIVS).toContain(DEFAULT_VOLT_DIV);
    expect(DEFAULT_TIME_DIV).toBe(5e-3);
    expect(DEFAULT_VOLT_DIV).toBe(1);
  });
  it('stepSeq moves along the sequence and clamps at the ends', () => {
    expect(stepSeq(TIME_DIVS, 5e-3, 1)).toBe(1e-2);
    expect(stepSeq(TIME_DIVS, 5e-3, -1)).toBe(2e-3);
    expect(stepSeq(TIME_DIVS, 5, 1)).toBe(5);
    expect(stepSeq(VOLT_DIVS, 0.01, -1)).toBe(0.01);
    expect(stepSeq(VOLT_DIVS, 0.4, 0)).toBe(0.5); // nearest
  });
});

describe('labels', () => {
  it('time', () => {
    expect([1e-6, 2e-4, 5e-3, 1, 5].map(formatTime)).toEqual(['1 µs', '200 µs', '5 ms', '1 s', '5 s']);
  });
  it('volts per division and readings', () => {
    expect([0.01, 0.5, 1, 5].map(formatVdiv)).toEqual(['10 mV', '500 mV', '1 V', '5 V']);
    expect([5, 3.3, -0.12, 0.0123, 0].map(formatV)).toEqual(['5.00 V', '3.30 V', '−120 mV', '12.3 mV', '0.00 V']);
  });
  it('frequency', () => {
    expect([0.5, 490, 1000, 976.56].map(formatHz)).toEqual(['0.500 Hz', '490 Hz', '1.00 kHz', '977 Hz']);
  });
});
