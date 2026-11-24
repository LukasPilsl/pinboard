import { describe, expect, it } from 'vitest';
import { chipLabel, type SerialStatus } from './serialApi';

const base: SerialStatus = { state: 'exposed', installed: true, port: '/dev/ttys004', sketchbook: null, board: 'uno', message: '' };

describe('chipLabel', () => {
  it('covers every state', () => {
    expect(chipLabel(base)).toBe('IDE port ready');
    expect(chipLabel({ ...base, installed: false })).toContain('install');
    expect(chipLabel({ ...base, state: 'blocked' })).toContain('Program mode');
    expect(chipLabel({ ...base, state: 'unsupported' })).toContain('com0com');
    expect(chipLabel({ ...base, state: 'installed' })).toContain('project');
    expect(chipLabel({ ...base, state: 'not_installed' })).toContain('not installed');
    expect(chipLabel({ ...base, state: 'needs_update', installed: false })).toContain('update needed');
  });
});
