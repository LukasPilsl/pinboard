<script lang="ts">
  import { onMount } from 'svelte';
  import uPlot from 'uplot';
  import 'uplot/dist/uPlot.min.css';
  import { serial } from './serialStore.svelte';
  import { theme } from '../theme.svelte';

  const COLORS = ['#00a3a8', '#e8a33d', '#d9669f', '#6aa6ff', '#8bc34a', '#c586f0', '#ef6b5b', '#9aa7ad'];
  let host: HTMLDivElement;
  let chart: uPlot | null = null;
  let shape = '';

  function cssVar(n: string) {
    return getComputedStyle(host).getPropertyValue(n).trim() || '#888';
  }

  function build(width: number, height: number) {
    const p = serial.plot;
    const grid = { stroke: cssVar('--p-grid'), width: 1 };
    const axis = { stroke: cssVar('--p-text-dim'), grid, ticks: { stroke: cssVar('--p-grid') }, font: '11px Inter Variable, sans-serif' };
    chart?.destroy();
    chart = new uPlot(
      {
        width,
        height,
        legend: { show: false },
        cursor: { drag: { x: false, y: false } },
        scales: { x: { time: false } },
        axes: [axis, { ...axis, size: 48 }],
        series: [{}, ...p.series.map((s, i) => ({ label: s.name, stroke: COLORS[i % COLORS.length], width: 1.6, spanGaps: false }))],
      },
      data(),
      host,
    );
    shape = p.series.map((s) => s.name).join('|') + theme.value;
  }

  function data(): uPlot.AlignedData {
    const p = serial.plot;
    return [p.xs, ...p.series.map((s) => s.values.map((v) => (Number.isNaN(v) ? null : v)))] as uPlot.AlignedData;
  }

  $effect(() => {
    serial.version;
    theme.value;
    if (!host || host.clientWidth === 0) return;
    const now = serial.plot.series.map((s) => s.name).join('|') + theme.value;
    if (!chart || now !== shape) build(host.clientWidth, host.clientHeight);
    else chart.setData(data());
  });

  onMount(() => {
    const ro = new ResizeObserver(() => {
      if (host.clientWidth === 0) return;
      if (!chart) build(host.clientWidth, host.clientHeight);
      else chart.setSize({ width: host.clientWidth, height: host.clientHeight });
    });
    ro.observe(host);
    return () => {
      ro.disconnect();
      chart?.destroy();
    };
  });
</script>

<div class="plot" data-testid="serial-plotter">
  <div class="chart" bind:this={host}></div>
  <ul class="legend">
    {#each serial.plot.series as s, i}
      <li><i style:background={COLORS[i % COLORS.length]}></i>{s.name}</li>
    {/each}
    {#if serial.plot.series.length === 0}
      <li class="hint">Send numbers like <code>a:1,b:2</code> over Serial to plot them.</li>
    {/if}
  </ul>
</div>

<style>
  .plot { display: flex; height: 100%; background: var(--p-console); }
  .chart { flex: 1; min-width: 0; padding: 8px 4px 0 0; }
  .legend {
    list-style: none; margin: 0; padding: 10px 14px; min-width: 130px; font-size: 12px;
    color: var(--p-text); border-left: 1px solid var(--p-border);
  }
  li { display: flex; align-items: center; gap: 8px; margin-bottom: 6px; }
  i { width: 10px; height: 10px; border-radius: 2px; }
  .hint { color: var(--p-text-dim); max-width: 180px; }
  code { font-family: var(--mono); }
</style>
