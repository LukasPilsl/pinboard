import { describe, expect, it } from 'vitest';
import { lineKind, sizeLines } from './buildStore.svelte';

describe('build output helpers', () => {
  it('classifies compiler lines', () => {
    expect(lineKind('a.ino:3:1: error: x', 'stderr')).toBe('err');
    expect(lineKind('a.ino:3:1: warning: y', 'stdout')).toBe('warn');
    expect(lineKind('Compiling...', 'stdout')).toBe('out');
  });
  it('formats the IDE size summary', () => {
    const l = sizeLines({ program_bytes: 924, max_program_bytes: 32256, data_bytes: 9, max_data_bytes: 2048 });
    expect(l[0]).toBe('Sketch uses 924 bytes (3%) of program storage space. Maximum is 32256 bytes.');
    expect(l[1]).toContain('Global variables use 9 bytes (0%)');
  });
});
