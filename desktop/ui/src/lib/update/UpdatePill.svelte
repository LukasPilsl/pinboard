<script lang="ts">
  import { onMount } from 'svelte';
  import { ArrowUpCircle, X } from '@lucide/svelte';
  import { updates, openRelease } from './store.svelte';

  onMount(() => updates.startup());
  const pill = $derived(updates.pill);
</script>

{#if pill}
  <span class="pill" data-testid="update-pill">
    <button type="button" class="go" data-testid="update-open" aria-label={`Update available: v${pill.version}. Open the release page`} title="Open the release page in your browser" onclick={() => void openRelease(pill.url)}>
      <ArrowUpCircle size={14} strokeWidth={1.75} />Update available: v{pill.version}
    </button>
    <button type="button" class="x" data-testid="update-dismiss" aria-label="Dismiss update notice for this session" title="Dismiss" onclick={() => (updates.dismissed = true)}>
      <X size={12} strokeWidth={2} />
    </button>
  </span>
{/if}

<style>
  .pill {
    display: inline-flex;
    align-items: center;
    height: 24px;
    border-radius: 12px;
    background: var(--accent-soft);
    color: var(--accent);
    font-size: var(--fs-sm);
    white-space: nowrap;
  }
  button {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    height: 100%;
    color: inherit;
  }
  .go {
    padding: 0 4px 0 9px;
    border-radius: 12px 0 0 12px;
    font-weight: 600;
  }
  .x {
    padding: 0 7px 0 3px;
    border-radius: 0 12px 12px 0;
    opacity: 0.8;
  }
  button:hover {
    background: var(--field-hover);
  }
</style>
