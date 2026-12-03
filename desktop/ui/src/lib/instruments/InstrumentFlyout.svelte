<script lang="ts">
  // Fold-out panel of the open instrument, docked on the left edge of the canvas (overlays it, never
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
  <section id="instrument-flyout" class="flyout" aria-label={inst.label} data-testid="instrument-flyout" onkeydown={onkey}>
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
    left: var(--sp-2);
    top: var(--sp-2);
    z-index: 30;
    width: 244px;
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    box-shadow: var(--shadow-pop);
    color: var(--text);
  }
  header {
    display: flex;
    align-items: center;
    gap: var(--sp-2);
    height: 36px;
    padding: 0 var(--sp-1) 0 var(--sp-3);
    border-bottom: 1px solid var(--border);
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
    border-radius: var(--radius-sm);
    color: var(--text-2);
  }
  .x:hover {
    background: var(--surface-hover);
    color: var(--text);
  }
  .body {
    padding: var(--sp-3);
  }
</style>
