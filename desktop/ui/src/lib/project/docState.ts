// Dirty/save state machine of the open document (pure; session.svelte.ts drives it).
export interface Doc {
  /** True until the first Save created a folder. */
  scratch: boolean;
  /** Circuit JSON as last saved (or the freshly opened/empty circuit). */
  baseline: string;
  /** Circuit JSON now. */
  current: string;
}
export type DocAction =
  | { type: 'loaded'; json: string; scratch: boolean }
  | { type: 'edited'; json: string }
  | { type: 'saved' };

export const initialDoc: Doc = { scratch: true, baseline: '', current: '' };

export function reduceDoc(d: Doc, a: DocAction): Doc {
  switch (a.type) {
    case 'loaded':
      return { scratch: a.scratch, baseline: a.json, current: a.json };
    case 'edited':
      return { ...d, current: a.json };
    case 'saved':
      return { scratch: false, baseline: d.current, current: d.current };
  }
}
export const isDirty = (d: Doc) => d.current !== d.baseline;
/** What Cmd+S does: a scratch project needs a location first. */
export const saveAction = (d: Doc): 'dialog' | 'write' => (d.scratch ? 'dialog' : 'write');
export const windowTitle = (name: string, d: Doc) => `${isDirty(d) ? '• ' : ''}${name} — Pinboard`;
