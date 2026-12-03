// Keyboard focus trap for modal dialogs (role="dialog" aria-modal="true").
// On mount, focus moves to [data-autofocus] or the first focusable element inside the dialog.
// Tab and Shift+Tab cycle inside the dialog, wrapping at both ends. On destroy, focus returns to the
// element that had focus before the dialog opened, unless focus has moved to something outside the
// dialog on purpose.

const FOCUSABLE = [
  'a[href]',
  'button:not([disabled])',
  'input:not([disabled]):not([type="hidden"])',
  'select:not([disabled])',
  'textarea:not([disabled])',
  '[tabindex]:not([tabindex="-1"])',
].join(',');

/**
 * Index that Tab (or Shift+Tab) moves to. `index` is the current element's position in the
 * focusable list, or -1 when focus is outside the dialog (Tab enters at the first element,
 * Shift+Tab at the last). Wraps at both ends.
 */
export function nextFocusIndex(count: number, index: number, shift: boolean): number {
  if (count <= 0) return -1;
  if (index < 0 || index >= count) return shift ? count - 1 : 0;
  if (shift) return index === 0 ? count - 1 : index - 1;
  return index === count - 1 ? 0 : index + 1;
}

function isHidden(el: HTMLElement): boolean {
  if (el.closest('[hidden], [inert]')) return true;
  const style = getComputedStyle(el);
  return style.display === 'none' || style.visibility === 'hidden';
}

/** Focusable, visible descendants of `root` in DOM order. */
export function focusableIn(root: HTMLElement): HTMLElement[] {
  return [...root.querySelectorAll<HTMLElement>(FOCUSABLE)].filter((el) => !isHidden(el));
}

/** Svelte action: `<div role="dialog" aria-modal="true" use:focusTrap>`. */
export function focusTrap(node: HTMLElement) {
  const opener = document.activeElement instanceof HTMLElement ? document.activeElement : null;

  const marked = node.querySelector<HTMLElement>('[data-autofocus]');
  const first = marked ?? focusableIn(node)[0];
  if (first) {
    first.focus();
  } else {
    if (!node.hasAttribute('tabindex')) node.tabIndex = -1;
    node.focus();
  }

  function onkeydown(e: KeyboardEvent) {
    if (e.key !== 'Tab' || e.altKey || e.ctrlKey || e.metaKey) return;
    const items = focusableIn(node);
    e.preventDefault();
    if (items.length === 0) {
      node.focus();
      return;
    }
    const current = items.indexOf(document.activeElement as HTMLElement);
    items[nextFocusIndex(items.length, current, e.shiftKey)].focus();
  }
  // Capture phase on document: keeps working when focus has drifted outside the dialog.
  document.addEventListener('keydown', onkeydown, true);

  return {
    destroy() {
      document.removeEventListener('keydown', onkeydown, true);
      const active = document.activeElement;
      const focusLost = !active || active === document.body || node.contains(active);
      if (opener && opener.isConnected && focusLost) opener.focus();
    },
  };
}
