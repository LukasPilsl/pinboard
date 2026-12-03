import { describe, expect, it } from 'vitest';
import { formatVolts, voltText } from './format';

describe('formatVolts', () => {
  it('shows 4 significant digits, V from 1 V up', () => {
    expect(voltText(3.3)).toBe('3.300 V');
    expect(voltText(5)).toBe('5.000 V');
    expect(voltText(12.5)).toBe('12.50 V');
    expect(voltText(2.4996)).toBe('2.500 V');
  });
  it('switches to mV below 1 V and keeps 4 digits', () => {
    expect(voltText(0.5)).toBe('500.0 mV');
    expect(voltText(0.0123456)).toBe('12.35 mV');
    expect(voltText(0.001)).toBe('1.000 mV');
    expect(voltText(0.00005)).toBe('0.0500 mV');
  });
  it('never prints 1000 mV: rolls over to V', () => {
    expect(voltText(0.99996)).toBe('1.000 V');
    expect(voltText(0.9996)).toBe('0.9996 V');
    expect(voltText(0.9994)).toBe('999.4 mV');
  });
  it('signs negative readings and never shows -0', () => {
    expect(formatVolts(-3.3)).toEqual({ sign: '−', num: '3.300', unit: 'V' });
    expect(voltText(-0.25)).toBe('−250.0 mV');
    expect(formatVolts(-1e-9)).toEqual({ sign: '', num: '0.000', unit: 'V' });
    expect(voltText(0)).toBe('0.000 V');
  });
  it('is total: NaN and Infinity read as zero, huge values stay finite text', () => {
    expect(voltText(NaN)).toBe('0.000 V');
    expect(voltText(Infinity)).toBe('0.000 V');
    expect(voltText(12345.6)).toBe('12346 V');
  });
  it('has a constant digit count in the usual range (no layout jitter)', () => {
    for (const v of [0.0011, 0.01, 0.1, 0.9, 1.1, 3.3, 4.99, 9.99, 10.5, 99.9]) {
      expect(formatVolts(v).num.replace('.', '').length).toBe(4);
    }
  });
});
