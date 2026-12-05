// Shared keyboard helpers: where a plain-key shortcut may fire, and how shortcuts are shown in tooltips.

export const isMac = typeof navigator !== 'undefined' && /Mac/.test(navigator.platform);

/** True when the key event targets something that takes typed text or owns its keys (inputs, the editor, selects, dialogs). */
export function isTypingTarget(t: EventTarget | null): boolean {
  const el = t as HTMLElement | null;
  if (!el || !el.closest) return false;
  return (
    !!el.closest('input, textarea, select, [contenteditable=""], [contenteditable="true"], .monaco-editor, [role="dialog"], [role="textbox"]') ||
    el.isContentEditable
  );
}

/** A plain key press: no Cmd/Ctrl/Alt/Shift. */
export const isPlainKey = (e: KeyboardEvent) => !e.metaKey && !e.ctrlKey && !e.altKey && !e.shiftKey;

/** Human label for a shortcut: `shortcutLabel('Z')` is "Ctrl+Z" or "⌘Z"; pass `{ mod: false }` for a bare key. */
export function shortcutLabel(key: string, opts: { mod?: boolean; shift?: boolean } = {}): string {
  const mod = opts.mod ?? true;
  if (isMac) return `${mod ? '⌘' : ''}${opts.shift ? '⇧' : ''}${key}`;
  return `${mod ? 'Ctrl+' : ''}${opts.shift ? 'Shift+' : ''}${key}`;
}
