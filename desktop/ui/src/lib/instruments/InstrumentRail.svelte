<script lang="ts">
  // Slim icon rail on the far left of Build mode: one toggle button per registered instrument.
  import { onDestroy } from 'svelte';
  import './all';
  import { instrumentHost } from './host.svelte';
  import { instruments } from './registry';

  // Leaving Build mode (or the project) closes the flyout, which switches the probes off.
  onDestroy(() => instrumentHost.close());

  function onkey(e: KeyboardEvent) {
    if (e.key === 'Escape' && instrumentHost.openId) {
      instrumentHost.close();
      e.stopPropagation();
    }
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<nav class="rail" aria-label="Instruments" data-testid="instrument-rail" onkeydown={onkey}>
  {#each instruments() as inst (inst.id)}
    {@const on = instrumentHost.isOpen(inst.id)}
    <button
      class="rb"
      class:on
      title={inst.label}
      aria-label={inst.label}
      aria-pressed={on}
      aria-controls="instrument-flyout"
      data-testid="instrument-{inst.id}"
      onclick={() => instrumentHost.toggle(inst.id)}
    >
      <inst.icon size={16} strokeWidth={1.75} />
    </button>
  {/each}
</nav>

<style>
  .rail {
    flex: none;
    width: 40px;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--sp-1);
    padding: var(--sp-2) 0;
    background: var(--surface);
    border-right: 1px solid var(--border);
  }
  .rb {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: var(--ctl-h);
    height: var(--ctl-h);
    border-radius: var(--radius-sm);
    color: var(--text-2);
  }
  .rb:hover {
    background: var(--surface-hover);
    color: var(--text);
  }
  .rb.on {
    background: var(--accent-soft);
    color: var(--accent);
  }
</style>
