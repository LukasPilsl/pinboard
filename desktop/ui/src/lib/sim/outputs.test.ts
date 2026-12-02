import { describe, expect, it } from 'vitest';
import { mergeOutputs } from './outputs';

describe('mergeOutputs', () => {
  it('passes part outputs through and adds legacy brightness', () => {
    expect(mergeOutputs({ m1: { rpm: 120 } }, 'm1', undefined, false)).toEqual({ rpm: 120, brightness: 0 });
  });
  it('legacy eased brightness wins over the engine value; lit falls back to 1', () => {
    expect(mergeOutputs({ l: { brightness: 1 } }, 'l', 0.4, false).brightness).toBe(0.4);
    expect(mergeOutputs({ l: { brightness: 0.7 } }, 'l', undefined, false).brightness).toBe(0.7);
    expect(mergeOutputs({}, 'l', undefined, true)).toEqual({ brightness: 1 });
  });
  it('unknown part has idle outputs', () => {
    expect(mergeOutputs({}, 'x', undefined, false)).toEqual({ brightness: 0 });
  });
});
