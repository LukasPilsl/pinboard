<script lang="ts">
  import { chipLabel } from './serialApi';
  import { serialUi, toggleSerialPanel } from './serialUi.svelte';
  const st = $derived(serialUi.st);
</script>

{#if st}
  <button class="chip" data-testid="serial-chip" data-serial-trigger data-state={st.state} aria-haspopup="dialog" aria-expanded={serialUi.open} onclick={toggleSerialPanel}>
    <i class:on={st.state === 'exposed' && st.installed} class:off={st.state === 'blocked'}></i>{chipLabel(st)}
  </button>
{/if}

<style>
  .chip {
    display: flex;
    align-items: center;
    gap: 6px;
    background: none;
    border: 0;
    color: inherit;
    font: inherit;
    cursor: pointer;
    padding: 0 6px;
    height: 20px;
    border-radius: var(--radius-sm);
  }
  .chip:hover {
    background: var(--surface-hover);
    color: var(--text);
  }
  .chip i {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--text-3);
  }
  .chip i.on {
    background: var(--success);
  }
  .chip i.off {
    background: var(--warn);
  }
</style>
