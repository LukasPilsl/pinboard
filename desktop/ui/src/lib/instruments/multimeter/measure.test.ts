import { describe, expect, it } from 'vitest';
import type { WireEnd } from '../../circuit/types';
import { probeKey, reading } from './measure';

const d13: WireEnd = { kind: 'board', pin: 'D13', slot: 'digital#3' };
const gnd1: WireEnd = { kind: 'board', pin: 'GND', slot: 'power#6' };
const gnd2: WireEnd = { kind: 'board', pin: 'GND', slot: 'power#7' };
const hole: WireEnd = { kind: 'hole', bb: 0, hole: 'a5' };
const pin: WireEnd = { kind: 'part', part: 'r1', pin: 'a' };

describe('probeKey', () => {
  it('is the core Node JSON, so equal nodes share a key', () => {
    expect(probeKey(d13)).toBe('{"BoardPin":"D13"}');
    expect(probeKey(hole)).toBe('{"Hole":{"breadboard":0,"hole":{"Strip":{"col":"a","row":5}}}}');
    expect(probeKey(pin)).toBe('{"Pin":{"component":"r1","pin":"a"}}');
    expect(probeKey(gnd1)).toBe(probeKey(gnd2)); // several physical GND pins are one node
  });
});

describe('reading', () => {
  const v = { [probeKey(d13)]: 5, [probeKey(gnd1)]: 0, [probeKey(hole)]: 1.7, [probeKey(pin)]: null as number | null };
  it('asks for both probes until both are placed', () => {
    expect(reading(null, null, v, true)).toEqual({ state: 'prompt' });
    expect(reading(d13, null, v, true)).toEqual({ state: 'prompt' });
    expect(reading(null, gnd1, v, true)).toEqual({ state: 'prompt' });
  });
  it('is V(+) - V(-)', () => {
    expect(reading(d13, gnd1, v, true)).toEqual({ state: 'value', volts: 5 });
    expect(reading(gnd2, d13, v, true)).toEqual({ state: 'value', volts: -5 });
    expect(reading(d13, hole, v, true)).toEqual({ state: 'value', volts: 5 - 1.7 });
  });
  it('waits without a simulation or an answer', () => {
    expect(reading(d13, gnd1, v, false)).toEqual({ state: 'wait', why: 'no-sim' });
    expect(reading(d13, gnd1, undefined, true)).toEqual({ state: 'wait', why: 'pending' });
    expect(reading(d13, gnd1, {}, true)).toEqual({ state: 'wait', why: 'pending' });
    expect(reading(d13, gnd1, { [probeKey(d13)]: 5 }, true)).toEqual({ state: 'wait', why: 'pending' });
  });
  it('reads open when either node is floating', () => {
    expect(reading(pin, gnd1, v, true)).toEqual({ state: 'open' });
    expect(reading(d13, pin, v, true)).toEqual({ state: 'open' });
  });
});
