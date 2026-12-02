<script lang="ts">
  import { ArrowDownToLine, Trash2, X } from '@lucide/svelte';
  import SerialMonitor from '../program/SerialMonitor.svelte';
  import SerialPlotter from '../program/SerialPlotter.svelte';
  import { serial } from '../program/serialStore.svelte';

  let { onclose }: { onclose: () => void } = $props();
  let tab = $state<'monitor' | 'plotter'>('monitor');
</script>

<section class="drawer" data-testid="build-serial-drawer" aria-label="Serial">
  <div class="dtabs" role="tablist">
    <button role="tab" aria-selected={tab === 'monitor'} class:on={tab === 'monitor'} onclick={() => (tab = 'monitor')}>Serial Monitor</button>
    <button role="tab" aria-selected={tab === 'plotter'} class:on={tab === 'plotter'} onclick={() => (tab = 'plotter')}>Serial Plotter</button>
    <span class="sp"></span>
    {#if tab === 'monitor'}
      <button class="ico" class:sel={serial.autoscroll} title="Autoscroll" aria-label="Autoscroll" aria-pressed={serial.autoscroll} onclick={() => (serial.autoscroll = !serial.autoscroll)}><ArrowDownToLine size={15} /></button>
    {/if}
    <button class="ico" title="Clear" aria-label="Clear" onclick={() => serial.clear()}><Trash2 size={15} /></button>
    <button class="ico" title="Close" aria-label="Close serial drawer" onclick={onclose}><X size={15} /></button>
  </div>
  <div class="dbody">
    {#if tab === 'monitor'}<SerialMonitor />{:else}<SerialPlotter />{/if}
  </div>
</section>

<style>
  .drawer { height: 240px; display: flex; flex-direction: column; background: var(--p-console); border-top: 1px solid var(--border); flex: none; }
  .dtabs { display: flex; align-items: center; gap: 2px; padding: 0 8px; background: var(--surface); border-bottom: 1px solid var(--border); height: 30px; flex: none; }
  .dtabs button[role='tab'] { background: none; border: 0; padding: 0 12px; height: 100%; font: inherit; font-size: 12px; color: var(--text-2); cursor: pointer; border-bottom: 2px solid transparent; }
  .dtabs button[role='tab'].on { color: var(--text); border-bottom-color: var(--accent); }
  .sp { flex: 1; }
  .ico { background: none; border: 0; color: var(--text-2); cursor: pointer; padding: 4px; border-radius: var(--radius-sm); display: flex; }
  .ico:hover, .ico.sel { color: var(--text); background: var(--surface-2); }
  .dbody { flex: 1; min-height: 0; }
</style>
