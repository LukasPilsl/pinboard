<script lang="ts">
  import { onMount } from 'svelte';
  import uPlot from 'uplot';
  import 'uplot/dist/uPlot.min.css';
  import { serial } from './serialStore.svelte';
  import { theme } from '../theme.svelte';

  // Series colours are the --plot-1..8 tokens (themed, contrast-checked against the plot background).
  const PLOT_COLORS = 8;
  const plotVar = (i: number) => `--plot-${(i % PLOT_COLORS) + 1}`;
  let host: HTMLDivElement;
  let chart: uPlot | null = null;
  let shape = '';
  const paused = $derived((serial.version, serial.plot.paused));
  const hasRows = $derived((serial.version, serial.plot.viewLen > 0));

  function cssVar(n: string) {
    return getComputedStyle(host).getPropertyValue(n).trim() || getComputedStyle(host).color;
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
        series: [{}, ...p.series.map((s, i) => ({ label: s.name, stroke: cssVar(plotVar(i)), width: 1.6, spanGaps: false, show: s.visible }))],
      },
      data(),
      host,
    );
    shape = shapeKey();
  }

  function shapeKey() {
    return serial.plot.series.map((s) => s.name).join('|') + theme.value;
  }

  function togglePause() {
    serial.plot.setPaused(!serial.plot.paused);
    serial.version++;
  }

  function toggleSeries(i: number) {
    const s = serial.plot.series[i];
    s.visible = !s.visible;
    chart?.setSeries(i + 1, { show: s.visible });
    serial.version++;
  }

  function exportCsv() {
    const url = URL.createObjectURL(new Blob([serial.plot.toCsv()], { type: 'text/csv' }));
    const a = document.createElement('a');
    a.href = url;
    a.download = 'plotter.csv';
    a.click();
    setTimeout(() => URL.revokeObjectURL(url), 1000);
  }

  function data(): uPlot.AlignedData {
    const p = serial.plot;
    const n = p.viewLen;
    return [p.xs.slice(0, n), ...p.series.map((s) => s.values.slice(0, n).map((v) => (Number.isNaN(v) ? null : v)))] as uPlot.AlignedData;
  }

  $effect(() => {
    serial.version;
    theme.value;
    if (!host || host.clientWidth === 0) return;
    const now = shapeKey();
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
      <li>
        <button class="leg" class:off={!s.visible} aria-pressed={s.visible} title="Show or hide {s.name}" onclick={() => toggleSeries(i)}>
          <i style:background="var({plotVar(i)})"></i>{s.name}
        </button>
      </li>
    {/each}
    {#if serial.plot.overflowed}
      <li class="hint">Only the first 16 series are plotted.</li>
    {/if}
    {#if serial.plot.series.length === 0}
      <li class="hint">Send numbers like <code>a:1,b:2</code> over Serial to plot them.</li>
    {/if}
  </ul>
  <div class="tools">
    <button data-testid="plot-pause" aria-pressed={paused} onclick={togglePause}>{paused ? 'Resume' : 'Pause'}</button>
    <button data-testid="plot-csv" disabled={!hasRows} onclick={exportCsv}>Export CSV</button>
  </div>
</div>

<style>
  .plot { display: flex; height: 100%; background: var(--p-console); }
  .chart { flex: 1; min-width: 0; padding: 8px 4px 0 0; }
  .tools { display: flex; flex-direction: column; gap: 6px; padding: 10px 10px 10px 0; }
  .tools button {
    font-size: 12px; padding: 5px 12px; border: 0; border-radius: var(--radius-md);
    background: var(--field); color: var(--p-text); cursor: pointer;
  }
  .tools button:disabled { opacity: 0.5; cursor: default; }
  .leg { display: flex; align-items: center; gap: 8px; background: none; border: 0; padding: 0; color: inherit; font: inherit; cursor: pointer; }
  .leg.off { opacity: 0.45; text-decoration: line-through; }
  .legend {
    list-style: none; margin: 0; padding: 10px 14px; min-width: 130px; font-size: 12px;
    color: var(--p-text); border-left: 1px solid var(--p-border);
  }
  li { display: flex; align-items: center; gap: 8px; margin-bottom: 6px; }
  i { width: 10px; height: 10px; border-radius: var(--radius-sm); }
  .hint { color: var(--p-text-dim); max-width: 180px; }
  code { font-family: var(--mono); }
</style>
