<script lang="ts">
  import { Gauge } from '@lucide/svelte';

  const MIN = 0.01;
  const MAX = 10;
  let { speed = $bindable(1) }: { speed?: number } = $props();

  // slider position 0..1000 <-> speed on a log scale
  const toPos = (s: number) => Math.round((Math.log(s / MIN) / Math.log(MAX / MIN)) * 1000);
  const toSpeed = (p: number) => MIN * Math.pow(MAX / MIN, p / 1000);
  const fmt = (s: number) => (s >= 1 ? s.toFixed(s >= 10 ? 0 : 1) : s.toFixed(2)) + '×';

  let pos = $state(toPos(speed));
  $effect(() => {
    speed = toSpeed(pos);
  });
  const fill = $derived(pos / 10);
</script>

<label class="speed" title={`Simulation speed ${fmt(speed)} (0.01× to 10×, log scale)`} data-testid="speed">
  <Gauge size={16} strokeWidth={1.75} />
  <span class="rail" style="--fill:{fill}%">
    <input type="range" min="0" max="1000" bind:value={pos} aria-label="Simulation speed" data-testid="speed-slider" />
  </span>
  <span class="val" data-testid="speed-value">{fmt(speed)}</span>
</label>

<style>
  .speed {
    display: flex;
    align-items: center;
    gap: var(--sp-2);
    color: var(--text-2);
  }
  .val {
    width: 40px;
    font-size: var(--fs-md);
    font-variant-numeric: tabular-nums;
    font-weight: 600;
    text-align: right;
    color: var(--text);
  }
  /* Track = flat bar; fill = solid accent bar of --fill width (no gradient). */
  .rail {
    position: relative;
    display: block;
    width: 110px;
    height: 16px;
  }
  .rail::before,
  .rail::after {
    content: '';
    position: absolute;
    left: 0;
    top: 6px;
    height: 4px;
    border-radius: 2px;
    pointer-events: none;
  }
  .rail::before {
    width: 100%;
    background: var(--border-strong);
  }
  .rail::after {
    width: var(--fill);
    background: var(--accent);
  }
  input[type='range'] {
    -webkit-appearance: none;
    appearance: none;
    position: relative;
    z-index: 1;
    display: block;
    width: 100%;
    height: 16px;
    margin: 0;
    background: transparent;
  }
  input[type='range']::-webkit-slider-runnable-track {
    background: transparent;
    height: 16px;
  }
  input[type='range']::-webkit-slider-thumb {
    -webkit-appearance: none;
    width: 12px;
    height: 12px;
    margin-top: 2px;
    border-radius: 50%;
    background: var(--surface);
    border: 2px solid var(--accent);
  }
  input[type='range']::-moz-range-thumb {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--surface);
    border: 2px solid var(--accent);
  }
</style>
