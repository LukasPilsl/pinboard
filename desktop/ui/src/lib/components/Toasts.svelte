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
    bottom: 40px;
    transform: translateX(-50%);
    display: flex;
    flex-direction: column;
    gap: var(--sp-2);
    align-items: center;
    z-index: 40;
    pointer-events: none;
  }
  .toast {
    pointer-events: auto;
    display: flex;
    align-items: flex-start;
    gap: var(--sp-2);
    max-width: 520px;
    padding: var(--sp-2) var(--sp-2) var(--sp-2) var(--sp-3);
    border-radius: var(--radius-md);
    background: var(--surface);
    border: 1px solid var(--border-strong);
    box-shadow: var(--shadow-pop);
    font-size: var(--fs-md);
    line-height: 1.4;
  }
  .toast.warn {
    border-color: var(--warn);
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
    color: var(--warn);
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
    width: 20px;
    height: 20px;
    border-radius: var(--radius-sm);
    color: var(--text-3);
  }
  button:hover {
    background: var(--surface-hover);
    color: var(--text);
  }
  .results {
    position: absolute;
    top: var(--sp-2);
    right: var(--sp-2);
    width: 340px;
    z-index: 35;
    background: var(--surface);
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-md);
    box-shadow: var(--shadow-pop);
  }
  .results header {
    display: flex;
    align-items: center;
    gap: var(--sp-2);
    padding: var(--sp-2) var(--sp-2) var(--sp-1) var(--sp-3);
    font-size: var(--fs-md);
  }
  .results header span {
    flex: 1;
    font-size: var(--fs-xs);
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: var(--warn);
  }
  .results header span.bad {
    color: var(--danger);
  }
  .results ul {
    list-style: none;
    margin: 0;
    padding: 0 var(--sp-2) var(--sp-2);
    display: flex;
    flex-direction: column;
    gap: var(--sp-1);
  }
  .results li {
    display: flex;
    gap: var(--sp-2);
    padding: 6px var(--sp-2);
    border-radius: var(--radius-sm);
    background: var(--surface-2);
    font-size: var(--fs-sm);
    line-height: 1.4;
  }
  li.error {
    color: var(--text);
    box-shadow: inset 2px 0 0 var(--danger);
  }
  li.warning {
    box-shadow: inset 2px 0 0 var(--warn);
  }
  li :global(svg) {
    flex: none;
    margin-top: 1px;
    color: var(--danger);
  }
  li.warning :global(svg) {
    color: var(--warn);
  }
  .ok {
    position: absolute;
    top: var(--sp-2);
    right: var(--sp-2);
    z-index: 35;
    display: flex;
    align-items: center;
    gap: var(--sp-2);
    padding: 6px var(--sp-3);
    border-radius: var(--radius-md);
    background: var(--surface);
    border: 1px solid var(--border-strong);
    box-shadow: var(--shadow-pop);
    font-size: var(--fs-sm);
    color: var(--success);
  }
</style>
