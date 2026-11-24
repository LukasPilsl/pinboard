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
  <Gauge size={16} />
  <input type="range" min="0" max="1000" bind:value={pos} style="--fill:{fill}%" aria-label="Simulation speed" data-testid="speed-slider" />
  <span class="val" data-testid="speed-value">{fmt(speed)}</span>
</label>

<style>
  .speed {
    display: flex;
    align-items: center;
    gap: 8px;
    color: var(--text-2);
  }
  .val {
    width: 40px;
    font-variant-numeric: tabular-nums;
    font-weight: 600;
    color: var(--text);
  }
  input[type='range'] {
    -webkit-appearance: none;
    appearance: none;
    width: 110px;
    height: 4px;
    border-radius: 4px;
    background: linear-gradient(to right, var(--accent) var(--fill), var(--border) var(--fill));
    outline-offset: 6px;
  }
  input[type='range']::-webkit-slider-thumb {
    -webkit-appearance: none;
    width: 16px;
    height: 16px;
    border-radius: 50%;
    background: var(--surface);
    border: 2px solid var(--accent);
    box-shadow: var(--shadow-sm);
    transition: transform 0.12s var(--ease);
  }
  input[type='range']::-webkit-slider-thumb:hover {
    transform: scale(1.15);
  }
</style>
