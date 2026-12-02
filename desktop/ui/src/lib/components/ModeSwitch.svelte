<script lang="ts">
  import { Wrench, Code } from '@lucide/svelte';

  let { mode = $bindable('build') }: { mode?: 'build' | 'program' } = $props();
</script>

<div class="seg" role="tablist" aria-label="Mode" data-mode={mode}>
  <span class="thumb"></span>
  <button role="tab" aria-selected={mode === 'build'} onclick={() => (mode = 'build')}><Wrench size={14} />Build</button>
  <button role="tab" aria-selected={mode === 'program'} onclick={() => (mode = 'program')}><Code size={14} />Program</button>
</div>

<style>
  .seg {
    position: relative;
    display: grid;
    grid-template-columns: 1fr 1fr;
    padding: 2px;
    background: var(--surface-2);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
  }
  .thumb {
    position: absolute;
    top: 2px;
    bottom: 2px;
    left: 2px;
    width: calc(50% - 2px);
    background: var(--surface);
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-sm);
  }
  .seg[data-mode='program'] .thumb {
    left: 50%;
  }
  button {
    position: relative;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    height: 24px;
    padding: 0 12px;
    font-size: var(--fs-md);
    font-weight: 500;
    color: var(--text-2);
  }
  button:hover {
    color: var(--text);
  }
  button[aria-selected='true'] {
    color: var(--text);
    font-weight: 600;
  }
</style>
