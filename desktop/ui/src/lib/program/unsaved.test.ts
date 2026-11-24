import { describe, expect, it } from 'vitest';
import { hasUnsavedWork, markSaved, restoreBuffer, saveOnLeave, type Buffer } from './unsaved';

// Module state is shared across tests in this file, so they run in order and each leaves it clean.
describe('leaving Program mode saves unsaved buffers', () => {
  it('writes dirty buffers on leave and leaves nothing pending', async () => {
    const files: Buffer[] = [
      { path: 'a.ino', saved: 'old', text: 'new' },
      { path: 'b.h', saved: 'same', text: 'same' },
    ];
    const written: Array<[string, string]> = [];
    await saveOnLeave('/p', files, async (p, t) => {
      written.push([p, t]);
    });
    expect(written).toEqual([['a.ino', 'new']]);
    expect(files[0].saved).toBe('new');
    expect(hasUnsavedWork(files)).toBe(false);
  });

  it('keeps a failed write pending so the next visit restores the text', async () => {
    const files: Buffer[] = [{ path: 'c.cpp', saved: 'disk', text: 'typed' }];
    await saveOnLeave('/p', files, async () => {
      throw new Error('disk full');
    });
    expect(hasUnsavedWork()).toBe(true);
    expect(restoreBuffer('/p', 'c.cpp', 'disk')).toEqual({ text: 'typed', saved: 'disk' });
  });

  it('clears the pending entry once the restored text is saved', () => {
    markSaved('/p', 'c.cpp', 'typed');
    expect(hasUnsavedWork()).toBe(false);
    expect(restoreBuffer('/p', 'c.cpp', 'disk')).toEqual({ text: 'disk', saved: 'disk' });
  });

  it('ignores a save of older text', async () => {
    const files: Buffer[] = [{ path: 'd.ino', saved: '', text: 'x' }];
    await saveOnLeave('/p', files, async () => {
      throw new Error('busy');
    });
    markSaved('/p', 'd.ino', 'older');
    expect(hasUnsavedWork()).toBe(true);
    markSaved('/p', 'd.ino', 'x');
    expect(hasUnsavedWork()).toBe(false);
  });

  it('does not leak pending text into another project with the same file name', async () => {
    const files: Buffer[] = [{ path: 'e.ino', saved: 'a', text: 'A-edit' }];
    await saveOnLeave('/projA', files, async () => {
      throw new Error('busy');
    });
    expect(restoreBuffer('/projB', 'e.ino', 'b-disk')).toEqual({ text: 'b-disk', saved: 'b-disk' });
    expect(restoreBuffer('/projA', 'e.ino', 'a').text).toBe('A-edit');
    markSaved('/projA', 'e.ino', 'A-edit');
  });
});
