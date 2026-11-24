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
    gap: 18px;
    height: var(--statusbar-h);
    padding: 0 14px;
    background: var(--surface);
    border-top: 1px solid var(--border);
    color: var(--text-3);
    font-size: 11.5px;
  }
  .mon {
    background: none;
    border: 0;
    padding: 0;
    font: inherit;
    color: inherit;
    cursor: pointer;
  }
  .mon.on {
    color: var(--text);
    text-decoration: underline;
  }
  .err {
    color: var(--danger);
  }
  .warn {
    color: var(--warn, #b7791f);
  }
  .sp {
    flex: 1;
  }
  .state {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  i {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--text-3);
  }
  i.on {
    background: var(--success);
  }
</style>
