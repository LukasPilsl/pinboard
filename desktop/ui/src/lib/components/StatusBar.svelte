<script lang="ts">
  import { sim } from '../sim/sim.svelte';
  import SerialPanel from '../serial/SerialPanel.svelte';
  let { board, monitorOpen = $bindable(false) }: { board: string; monitorOpen?: boolean } = $props();
  const running = $derived(sim.running);
  const fmtSpeed = (s: number) => (s >= 1 ? s.toFixed(s >= 10 ? 0 : 1) : s.toFixed(2)) + '×';
  const achieved = $derived(sim.achieved);
  const limited = $derived(achieved !== null && achieved < 0.9 * sim.speed);
  const mhz = $derived(+(sim.clockHz / 1e6).toFixed(2));
  const status = $derived(sim.error ?? (sim.loaded ? 'Ready' : 'No program loaded'));
</script>

<footer class="status">
  <span class="state" data-testid="run-state"><i class:on={running}></i>{running ? 'Running' : sim.paused ? 'Paused' : 'Stopped'}</span>
  <span>{board}</span>
  {#if sim.program}<span data-testid="program-name">{sim.program}</span>{/if}
  <span class="sp"></span>
  <span data-testid="sim-time" class:warn={limited} title={limited ? 'limited by CPU' : undefined} data-limited={limited}>
    t = {sim.simSeconds.toFixed(2)} s at {achieved === null ? fmtSpeed(sim.speed) : fmtSpeed(achieved)}{achieved !== null && Math.abs(achieved - sim.speed) / sim.speed > 0.05 ? ` (${fmtSpeed(sim.speed)} requested)` : ''}
  </span>
  <span>{mhz} MHz</span>
  <button class="mon" class:on={monitorOpen} data-testid="serial-monitor-toggle" aria-pressed={monitorOpen} title="Show what the sketch prints and send text to it" onclick={() => (monitorOpen = !monitorOpen)}>Serial Monitor</button>
  <SerialPanel />
  <span class:err={!!sim.error}>{status}</span>
</footer>

<style>
  .status {
    display: flex;
    align-items: center;
    gap: var(--sp-4);
    height: var(--statusbar-h);
    padding: 0 var(--sp-3);
    background: var(--surface);
    border-top: 1px solid var(--border);
    color: var(--text-2);
    font-size: var(--fs-sm);
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }
  .mon {
    background: none;
    border: 0;
    padding: 0 6px;
    height: 20px;
    border-radius: var(--radius-sm);
    transition: background var(--dur) var(--ease);
    font: inherit;
    color: inherit;
    cursor: pointer;
  }
  .mon:hover {
    background: var(--surface-hover);
    color: var(--text);
  }
  .mon.on {
    background: var(--accent-soft);
    color: var(--accent);
  }
  .err {
    color: var(--danger);
  }
  .warn {
    color: var(--warn);
  }
  .sp {
    flex: 1;
  }
  .state {
    display: flex;
    align-items: center;
    gap: 6px;
    color: var(--text);
  }
  i {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--text-3);
  }
  i.on {
    background: var(--signal);
  }
</style>
