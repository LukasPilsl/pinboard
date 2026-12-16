import { afterEach, describe, expect, it, vi } from 'vitest';
import { chipLabel, serialSetIdentify, serialStatus, type SerialStatus } from './serialApi';

const base: SerialStatus = { state: 'exposed', installed: true, port: '/dev/ttys004', sketchbook: null, board: 'uno', project: 'saved', message: '', identify_as_arduino: false };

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

describe('identify_as_arduino (browser mock stands in for the backend setting)', () => {
  afterEach(() => vi.unstubAllGlobals());

  it('defaults to off, turns on and persists, turns off again', async () => {
    const store = new Map<string, string>();
    vi.stubGlobal('localStorage', {
      getItem: (k: string) => store.get(k) ?? null,
      setItem: (k: string, v: string) => void store.set(k, v),
    });
    vi.stubGlobal('window', {});
    expect((await serialStatus()).identify_as_arduino).toBe(false);
    await serialSetIdentify(true);
    expect((await serialStatus()).identify_as_arduino).toBe(true);
    await serialSetIdentify(false);
    expect((await serialStatus()).identify_as_arduino).toBe(false);
  });
});
