<script lang="ts">
  // Fold-out panel of the open instrument, docked on the right edge (left of the rail) of the canvas (overlays it, never
  // shifts the board). Esc inside it closes it and returns focus to the rail button.
  import { X } from '@lucide/svelte';
  import type { CircuitStore } from '../circuit/store.svelte';
  import { instrumentHost } from './host.svelte';
  import { instrumentById } from './registry';

  let { store }: { store: CircuitStore } = $props();
  const inst = $derived(instrumentById(instrumentHost.openId));

  function close() {
    const id = instrumentHost.openId;
    instrumentHost.close();
    if (id) document.querySelector<HTMLElement>(`[data-testid="instrument-${id}"]`)?.focus();
  }
  function onkey(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      e.stopPropagation();
      close();
    }
  }
</script>

{#if inst}
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
  <section id="instrument-flyout" class="flyout" style:width={inst.width ? `${inst.width}px` : undefined} aria-label={inst.label} data-testid="instrument-flyout" onkeydown={onkey}>
    <header>
      <inst.icon size={16} strokeWidth={1.75} />
      <h2>{inst.label}</h2>
      <button class="x" title="Close" aria-label="Close {inst.label}" data-testid="instrument-close" onclick={close}>
        <X size={16} strokeWidth={1.75} />
      </button>
    </header>
    <div class="body">
      <inst.panel {store} />
    </div>
  </section>
{/if}

<style>
  .flyout {
    position: absolute;
    right: var(--sp-2);
    top: var(--sp-2);
    z-index: 30;
    width: 244px;
    max-width: calc(100% - 2 * var(--sp-2));
    background: var(--surface);
    border-radius: var(--radius-lg);
    box-shadow: var(--shadow-pop);
    color: var(--text);
    /* Never taller than the canvas area, and it stops above the zoom control and the toasts (bottom reserve): the body scrolls, the header (with Close) stays put. */
    max-height: calc(100% - var(--sp-2) - var(--flyout-reserve, 150px));
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }
  header {
    flex: none;
    display: flex;
    align-items: center;
    gap: var(--sp-2);
    height: 40px;
    padding: var(--sp-1) var(--sp-1) 0 var(--sp-3);
    color: var(--text-2);
  }
  h2 {
    flex: 1;
    margin: 0;
    font-size: var(--fs-md);
    font-weight: 600;
    color: var(--text);
  }
  .x {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: var(--ctl-h);
    height: var(--ctl-h);
    border-radius: var(--radius-md);
    color: var(--text-2);
  }
  .x:hover {
    background: var(--field);
    color: var(--text);
  }
  .body {
    flex: 1 1 auto;
    min-height: 0;
    overflow-y: auto;
    overscroll-behavior: contain;
    padding: var(--sp-3);
  }
</style>
