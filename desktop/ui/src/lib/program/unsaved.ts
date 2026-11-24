// Unsaved source buffers must survive leaving Program mode (ProgramMode unmounts when the user
// switches to Build). Dirty buffers are written on leave. A write that has not completed, or
// failed, stays in `pending` so the next visit shows the text instead of the older file on disk.
export interface Buffer {
  path: string;
  saved: string;
  text: string;
}
export type Writer = (path: string, text: string) => Promise<void>;

// Keyed by project dir + relative path, so two projects with the same file name never mix.
const pending = new Map<string, string>();
const key = (dir: string, path: string) => `${dir}\0${path}`;

/** True while any buffer's text is not on disk yet (for the close guard). */
export const hasUnsavedWork = (files: Buffer[] = []): boolean =>
  pending.size > 0 || files.some((f) => f.text !== f.saved);

/** Called when a file is written successfully; clears its pending entry if it is still current. */
export function markSaved(dir: string, path: string, text: string): void {
  if (pending.get(key(dir, path)) === text) pending.delete(key(dir, path));
}

/** Writes every dirty buffer. Failed writes stay pending (the write is not dropped). */
export async function saveOnLeave(dir: string, files: Buffer[], write: Writer): Promise<void> {
  const dirty = files.filter((f) => f.text !== f.saved);
  for (const f of dirty) pending.set(key(dir, f.path), f.text);
  await Promise.allSettled(
    dirty.map(async (f) => {
      const text = f.text;
      await write(f.path, text);
      f.saved = text;
      markSaved(dir, f.path, text);
    }),
  );
}

/** Buffer for `path` on mount: a pending (unsaved) text wins over the file on disk. */
export function restoreBuffer(dir: string, path: string, diskText: string): { text: string; saved: string } {
  return { text: pending.get(key(dir, path)) ?? diskText, saved: diskText };
}
