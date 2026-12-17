<script lang="ts">
  import { X } from '@lucide/svelte';
  import { serialUi, openSerialPanel, dismissHint } from './serialUi.svelte';
  // One-time hint: shown on first launch where the feature exists (not on Windows), gone for good once dismissed or used.
  const show = $derived(!serialUi.hintDismissed && !!serialUi.st && serialUi.st.state !== 'unsupported' && !serialUi.open);
  // Program mode draws its toolbar under the top bar; the chip drops below that row so it does not cover the toolbar's right end.
  let { program = false }: { program?: boolean } = $props();
</script>

{#if show}
  <div class="hint" class:program data-testid="ide-hint" role="note" aria-label="Tip">
    <span>Use Arduino IDE 2.x with this board:</span>
    <button class="go" data-testid="ide-hint-connect" onclick={openSerialPanel}>Connect</button>
    <button class="x" data-testid="ide-hint-dismiss" aria-label="Dismiss tip" onclick={dismissHint}><X size={14} /></button>
  </div>
{/if}

<style>
  .hint {
    position: fixed;
    top: calc(var(--topbar-h) + 8px);
    right: 72px; /* clear of the instrument rail on the far right */
    z-index: 50;
    display: flex;
    align-items: center;
    gap: var(--sp-2);
    padding: 6px 6px 6px var(--sp-3);
    max-width: calc(100vw - 32px);
    background: var(--surface);
    color: var(--text);
    border-radius: var(--radius-pill);
    box-shadow: var(--shadow-pop);
    font-size: var(--fs-sm);
  }
  .hint.program {
    top: calc(var(--topbar-h) + 48px);
  }
  .go {
    height: 24px;
    padding: 0 var(--sp-3);
    border-radius: var(--radius-pill);
    background: var(--accent);
    color: var(--accent-text);
    font: inherit;
    font-weight: 500;
    cursor: pointer;
  }
  .go:hover {
    background: var(--accent-hover);
  }
  .x {
    display: grid;
    place-items: center;
    width: 24px;
    height: 24px;
    border-radius: 50%;
    color: var(--text-2);
    cursor: pointer;
  }
  .x:hover {
    background: var(--field);
    color: var(--text);
  }
</style>
