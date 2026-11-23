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
    padding: 3px;
    background: var(--surface-2);
    border-radius: var(--radius-pill);
  }
  .thumb {
    position: absolute;
    top: 3px;
    bottom: 3px;
    left: 3px;
    width: calc(50% - 3px);
    background: var(--surface);
    border-radius: var(--radius-pill);
    box-shadow: var(--shadow-sm);
    transition: transform 0.2s var(--ease);
  }
  .seg[data-mode='program'] .thumb {
    transform: translateX(100%);
  }
  button {
    position: relative;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    height: 28px;
    padding: 0 14px;
    font-weight: 550;
    color: var(--text-3);
  }
  button[aria-selected='true'] {
    color: var(--text);
  }
</style>
