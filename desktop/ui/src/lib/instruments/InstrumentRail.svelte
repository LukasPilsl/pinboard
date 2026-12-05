<script lang="ts">
  // Slim icon rail on the far right of Build mode: one toggle button per registered instrument.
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
    background: var(--surface-2);
    z-index: 31;
    position: relative;
  }
  .rb {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: var(--ctl-h);
    height: var(--ctl-h);
    position: relative;
    border-radius: var(--radius-md);
    color: var(--text-2);
    transition: background var(--dur) var(--ease), color var(--dur) var(--ease);
  }
  .rb:hover {
    background: var(--field);
    color: var(--text);
  }
  /* open instrument: accent bar on the rail's left edge, the same language as the 2 px tab underline */
  .rb.on {
    color: var(--accent);
  }
  .rb.on::before {
    content: '';
    position: absolute;
    left: 1px;
    top: 8px;
    bottom: 8px;
    width: 2px;
    border-radius: var(--radius-pill);
    background: var(--accent);
  }
</style>
