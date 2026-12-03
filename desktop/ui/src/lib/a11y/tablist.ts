// Keyboard model for a horizontal ARIA tablist (WAI-ARIA tabs pattern, automatic activation):
// ArrowLeft/ArrowRight move to the previous/next tab (wrapping), Home/End jump to the first/last.
// The newly focused tab is activated by clicking it, so each tablist keeps its own onclick handler.

/** Index to move to for a key press, or -1 when the key is not a tablist key. */
export function nextTabIndex(key: string, current: number, count: number): number {
  if (count <= 0) return -1;
  switch (key) {
    case 'ArrowRight':
      return (current + 1) % count;
    case 'ArrowLeft':
      return (current - 1 + count) % count;
    case 'Home':
      return 0;
    case 'End':
      return count - 1;
    default:
      return -1;
  }
}

/** Svelte action for the element carrying role="tablist". */
export function tablist(node: HTMLElement) {
  function onkeydown(e: KeyboardEvent) {
    if (e.altKey || e.ctrlKey || e.metaKey) return;
    const tabs = [...node.querySelectorAll<HTMLElement>('[role="tab"]')];
    const cur = tabs.indexOf((e.target as HTMLElement).closest<HTMLElement>('[role="tab"]')!);
    if (cur < 0) return;
    const next = nextTabIndex(e.key, cur, tabs.length);
    if (next < 0) return;
    e.preventDefault();
    tabs[next].focus();
    tabs[next].click();
  }
  node.addEventListener('keydown', onkeydown);
  return { destroy: () => node.removeEventListener('keydown', onkeydown) };
}
