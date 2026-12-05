<script lang="ts">
  import { Wrench, Code } from '@lucide/svelte';
  import { tablist } from '../a11y/tablist';
  import { shortcutLabel } from '../keys';

  let { mode = $bindable('build') }: { mode?: 'build' | 'program' } = $props();
</script>

<!-- Text tabs on a borderless track; one 2 px accent underline slides between them (transform only). -->
<div class="tabs" role="tablist" aria-label="Mode" data-mode={mode} use:tablist>
  <button role="tab" id="mode-tab-build" title="Build ({shortcutLabel('1')})" aria-controls="mode-panel" tabindex={mode === 'build' ? 0 : -1} aria-selected={mode === 'build'} onclick={() => (mode = 'build')}><Wrench size={14} />Build</button>
  <button role="tab" id="mode-tab-program" title="Program ({shortcutLabel('2')})" aria-controls="mode-panel" tabindex={mode === 'program' ? 0 : -1} aria-selected={mode === 'program'} onclick={() => (mode = 'program')}><Code size={14} />Program</button>
  <span class="ind" aria-hidden="true"></span>
</div>

<style>
  .tabs {
    position: relative;
    display: grid;
    grid-template-columns: 1fr 1fr;
    align-self: stretch;
  }
  button {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    padding: 0 var(--sp-3);
    font-size: var(--fs-md);
    font-weight: 500;
    color: var(--text-2);
    transition: color var(--dur) var(--ease);
  }
  button:hover {
    color: var(--text);
  }
  button[aria-selected='true'] {
    color: var(--text);
    font-weight: 600;
  }
  button:focus-visible {
    border-radius: var(--radius-md);
  }
  .ind {
    position: absolute;
    left: 0;
    bottom: 0;
    width: 50%;
    height: 2px;
    padding: 0 var(--sp-3);
    background: var(--accent);
    background-clip: content-box;
    transition: transform var(--dur) var(--ease);
  }
  .tabs[data-mode='program'] .ind {
    transform: translateX(100%);
  }
</style>
