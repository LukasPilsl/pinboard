import { describe, expect, it } from 'vitest';
import { describeLevel, pinIndex } from './pinmap';

describe('pinIndex', () => {
  it('maps Uno digital and analog pins', () => {
    expect(pinIndex('D13', 'uno')).toBe(13);
    expect(pinIndex('A0', 'uno')).toBe(14);
    expect(pinIndex('A5', 'uno')).toBe(19);
  });
  it('maps Mega analog pins to 54..69', () => {
    expect(pinIndex('D53', 'mega2560')).toBe(53);
    expect(pinIndex('A0', 'mega2560')).toBe(54);
    expect(pinIndex('A15', 'mega2560')).toBe(69);
  });
  it('ignores power and other pins', () => {
    for (const n of ['GND', '5V', 'RESET', 'AREF']) expect(pinIndex(n, 'uno')).toBeNull();
  });
});

describe('describeLevel', () => {
  it('reads level and direction', () => {
    expect(describeLevel({ level: true, driven: true })).toBe('HIGH (output)');
    expect(describeLevel({ level: false, driven: null })).toBe('LOW (input)');
    expect(describeLevel(undefined)).toBeNull();
  });
});
