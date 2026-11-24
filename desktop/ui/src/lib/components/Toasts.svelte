<script lang="ts">
  import { X, TriangleAlert, CircleCheck, Info, CircleX } from '@lucide/svelte';
  import type { CircuitStore } from '../circuit/store.svelte';

  let { store }: { store: CircuitStore } = $props();
  const result = $derived(store.result);
</script>

<div class="stack" aria-live="polite" data-testid="toasts">
  {#each store.toasts as t (t.id)}
    <div class="toast {t.kind}" data-testid="toast" data-kind={t.kind}>
      <span class="ic">
        {#if t.kind === 'error'}<CircleX size={17} />{:else if t.kind === 'warn'}<TriangleAlert size={17} />{:else}<Info size={17} />{/if}
      </span>
      <span class="msg">{t.text}</span>
      <button aria-label="Dismiss" onclick={() => store.dismiss(t.id)}><X size={14} /></button>
    </div>
  {/each}
</div>

{#if result && result.diagnostics.length}
  <aside class="results" data-testid="check-results">
    <header>
      <b>Circuit check</b>
      <span class:bad={!result.ok}>{result.ok ? 'warnings' : 'problems'}</span>
      <button aria-label="Close results" onclick={() => (store.result = null)}><X size={14} /></button>
    </header>
    <ul>
      {#each result.diagnostics as d}
        <li class={d.severity}>
          {#if d.severity === 'error'}<CircleX size={15} />{:else}<TriangleAlert size={15} />{/if}
          <span>{d.message}</span>
        </li>
      {/each}
    </ul>
  </aside>
{:else if result}
  <div class="ok" data-testid="check-ok"><CircleCheck size={16} /> No problems found</div>
{/if}

<style>
  .stack {
    position: absolute;
    left: 50%;
    bottom: 54px;
    transform: translateX(-50%);
    display: flex;
    flex-direction: column;
    gap: 8px;
    align-items: center;
    z-index: 40;
    pointer-events: none;
  }
  .toast {
    pointer-events: auto;
    display: flex;
    align-items: flex-start;
    gap: 10px;
    max-width: 520px;
    padding: 10px 10px 10px 12px;
    border-radius: var(--radius-md);
    background: var(--surface);
    border: 1px solid var(--border);
    box-shadow: var(--shadow-lg);
    font-size: 13px;
    line-height: 1.4;
    animation: fade-up 0.2s var(--ease);
  }
  .toast.warn {
    border-color: #e8a23a;
  }
  .toast.error {
    border-color: var(--danger);
  }
  .ic {
    display: grid;
    padding-top: 1px;
    color: var(--accent);
  }
  .warn .ic {
    color: #d68a1f;
  }
  .error .ic {
    color: var(--danger);
  }
  .msg {
    flex: 1;
  }
  button {
    display: grid;
    place-items: center;
    width: 22px;
    height: 22px;
    border-radius: 6px;
    color: var(--text-3);
  }
  button:hover {
    background: var(--surface-hover);
  }
  .results {
    position: absolute;
    top: 12px;
    right: 12px;
    width: 340px;
    z-index: 35;
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    box-shadow: var(--shadow-lg);
    animation: fade-up 0.2s var(--ease);
  }
  .results header {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 10px 10px 6px 14px;
    font-size: 13px;
  }
  .results header span {
    flex: 1;
    font-size: 11px;
    font-weight: 650;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: #d68a1f;
  }
  .results header span.bad {
    color: var(--danger);
  }
  .results ul {
    list-style: none;
    margin: 0;
    padding: 0 10px 10px;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .results li {
    display: flex;
    gap: 8px;
    padding: 8px 10px;
    border-radius: var(--radius-sm);
    background: var(--surface-2);
    font-size: 12.5px;
    line-height: 1.4;
  }
  li.error {
    color: var(--text);
    box-shadow: inset 3px 0 0 var(--danger);
  }
  li.warning {
    box-shadow: inset 3px 0 0 #e8a23a;
  }
  li :global(svg) {
    flex: none;
    margin-top: 1px;
    color: var(--danger);
  }
  li.warning :global(svg) {
    color: #d68a1f;
  }
  .ok {
    position: absolute;
    top: 12px;
    right: 12px;
    z-index: 35;
    display: flex;
    align-items: center;
    gap: 7px;
    padding: 8px 12px;
    border-radius: var(--radius-pill);
    background: var(--surface);
    border: 1px solid var(--border);
    box-shadow: var(--shadow-md);
    font-size: 12.5px;
    color: var(--success);
  }
</style>
