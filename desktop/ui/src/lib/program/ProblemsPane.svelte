<script lang="ts">
  import { CircleX, TriangleAlert, Info } from '@lucide/svelte';
  import { build } from './buildStore.svelte';
  import type { Diag } from './programApi';

  let { ongoto }: { ongoto: (d: Diag) => void } = $props();
</script>

<div class="problems" data-testid="problems-pane">
  {#if build.diags.length === 0}
    <div class="empty">No problems.</div>
  {/if}
  {#each build.diags as d}
    <button class="row" disabled={d.line == null} onclick={() => ongoto(d)}>
      {#if d.severity === 'error'}<CircleX size={14} color="var(--p-err)" />
      {:else if d.severity === 'warning'}<TriangleAlert size={14} color="var(--p-warn)" />
      {:else}<Info size={14} color="var(--p-text-dim)" />{/if}
      <span class="msg">{d.message}</span>
      <span class="loc">{d.file ?? ''}{d.line != null ? `:${d.line}${d.col != null ? ':' + d.col : ''}` : ''}</span>
    </button>
  {/each}
</div>

<style>
  .problems { height: 100%; overflow: auto; background: var(--p-console); padding: 4px 0; }
  .empty { padding: 10px 14px; color: var(--p-text-dim); font-size: 12.5px; }
  .row {
    display: flex; align-items: center; gap: 8px; width: 100%;
    padding: 4px 14px; text-align: left; font-size: 12.5px; color: var(--p-text);
  }
  .row:not(:disabled):hover { background: var(--p-hover); }
  .msg { flex: 1; font-family: var(--mono); }
  .loc { color: var(--p-text-dim); font-family: var(--mono); }
</style>
