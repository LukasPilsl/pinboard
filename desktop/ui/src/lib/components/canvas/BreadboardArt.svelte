<script lang="ts">
  // One breadboard, drawn in cell units (1 cell = 2.54 mm) inside a group that applies origin and rotation.
  // Styling only: hole coordinates and ids come straight from the layout.
  import { PITCH } from '../../circuit/geometry';
  import SoftShadow from './SoftShadow.svelte';
  import { theme } from '../../theme.svelte';
  import type { BB, Layout } from '../../circuit/types';

  interface Props {
    bb: BB;
    layout: Layout;
    k: number; // screen px per mm: hides labels that would be unreadable
    selected?: boolean;
    ghost?: 'ok' | 'bad' | null;
  }
  let { bb, layout, k, selected = false, ghost = null }: Props = $props();

  const w = $derived(layout.w);
  const h = $derived(layout.h);
  const matrix = $derived(
    [
      `matrix(1 0 0 1 0 0)`,
      `matrix(0 1 -1 0 ${h - 1} 0)`,
      `matrix(-1 0 0 -1 ${w - 1} ${h - 1})`,
      `matrix(0 -1 1 0 0 ${w - 1})`,
    ][bb.rot % 4],
  );
  const ys = $derived(layout.holes.map((x) => x.y));
  const minY = $derived(Math.min(...ys));
  const maxY = $derived(Math.max(...ys));
  const hasRails = $derived(layout.rail_len > 0);
  const pad = $derived(hasRails ? 0.5 : 1.0);
  const body = $derived({ x: 0.3, y: minY - pad, w: w - 0.6, h: maxY - minY + 2 * pad });

  /** Holes as dark rounded squares: one path each for rim, pit and contact glint (830 DOM nodes would be slow).
   * Round joins on a same-coloured stroke give the rounded corners. */
  const S = 0.34;
  const sq = (x: number, y: number, s: number, dy = 0) => `M${x - s / 2} ${y - s / 2 + dy}h${s}v${s}h${-s}z`;
  const pitPath = $derived(layout.holes.map((x) => sq(x.x, x.y, S)).join(''));
  const rimPath = $derived(layout.holes.map((x) => sq(x.x, x.y, S + 0.12, 0.02)).join(''));
  const glintPath = $derived(layout.holes.map((x) => `M${x.x - 0.11} ${x.y + 0.06}h0.22v0.1h-0.22z`).join(''));

  // Power rail lines (red plus, blue minus), one per rail segment, broken into groups of five holes like real boards.
  const rails = $derived.by(() => {
    const seg = new Map<string, { xs: number[]; y: number; plus: boolean; top: boolean }>();
    for (const x of layout.holes) {
      if (!x.net.startsWith('r')) continue;
      const cur = seg.get(x.net);
      if (cur) cur.xs.push(x.x);
      else seg.set(x.net, { xs: [x.x], y: x.y, plus: x.id[1] === '+', top: x.id[0] === 'T' });
    }
    const out: { x0: number; x1: number; ly: number; plus: boolean }[] = [];
    for (const s of seg.values()) {
      const xs = [...s.xs].sort((a, b) => a - b);
      const ly = s.plus ? (s.top ? s.y - 0.55 : s.y + 0.55) : s.top ? s.y + 0.55 : s.y - 0.55;
      let start = 0;
      for (let i = 1; i <= xs.length; i++) {
        if (i === xs.length || xs[i] - xs[i - 1] > 1.5) {
          for (let c = start; c < i; c += 5) out.push({ x0: xs[c] - 0.35, x1: xs[Math.min(c + 4, i - 1)] + 0.35, ly, plus: s.plus });
          start = i;
        }
      }
    }
    return out;
  });

  // Column numbers every five rows, small, above the top strip and below the bottom strip; letters at the left edge.
  const nums = $derived.by(() => {
    const out: number[] = [];
    for (let r = 1; r <= layout.rows; r++) if (r === 1 || r % 5 === 0) out.push(r);
    return out;
  });
  const stripRows = $derived(layout.rows > 0 ? [3, 4, 5, 6, 7, 10, 11, 12, 13, 14] : []);
  const letters = 'abcdefghij';
  const showText = $derived(k * PITCH >= 11);
  const tint = $derived(ghost === 'bad' ? '#e5484d' : ghost === 'ok' ? '#00979d' : null);
</script>

<defs>
  <linearGradient id="bb-bevel" x1="0" y1="0" x2="0" y2="1">
    <stop offset="0" stop-color="#ffffff" stop-opacity="0.55" />
    <stop offset="0.08" stop-color="#ffffff" stop-opacity="0" />
    <stop offset="0.9" stop-color="#6b6450" stop-opacity="0" />
    <stop offset="1" stop-color="#6b6450" stop-opacity="0.18" />
  </linearGradient>
</defs>

<g
  class="bb"
  data-testid={ghost ? 'breadboard-ghost' : 'breadboard'}
  data-bb={bb.id}
  data-preset={bb.preset}
  data-rot={bb.rot}
  opacity={ghost ? 0.72 : 1}
  transform={`translate(${bb.x * PITCH} ${bb.y * PITCH}) scale(${PITCH}) ${matrix}`}
>
  {#if !ghost}
    <!-- Dark theme: a fainter shadow, so the near-black rim does not show around the board edge. -->
    <SoftShadow rect={body} rx={0.7} spread={0.6} dy={0.1} opacity={theme.value === 'dark' ? 0.06 : 0.1} />
  {/if}
  <rect x={body.x} y={body.y} width={body.w} height={body.h} rx="0.7" class="body" />
  <rect x={body.x} y={body.y} width={body.w} height={body.h} rx="0.7" fill="url(#bb-bevel)" />
  <rect x={body.x + 0.06} y={body.y + 0.06} width={body.w - 0.12} height={body.h - 0.12} rx="0.64" class="rim" />
  <rect x={body.x} y={body.y} width={body.w} height={body.h} rx="0.7" class="edge" />
  {#if tint}
    <rect x={body.x} y={body.y} width={body.w} height={body.h} rx="0.7" fill={tint} opacity="0.18" stroke={tint} stroke-width="0.12" />
  {/if}
  {#if layout.rows}
    <!-- recessed centre trench between rows e and f -->
    <rect x={body.x + 0.08} y="7.85" width={body.w - 0.16} height="1.3" rx="0.12" class="trench-lip" />
    <rect x={body.x + 0.14} y="7.95" width={body.w - 0.28} height="1.1" rx="0.08" class="trench" />
    <rect x={body.x + 0.14} y="7.95" width={body.w - 0.28} height="0.16" class="trench-shade" />
    <rect x={body.x + 0.14} y="8.9" width={body.w - 0.28} height="0.1" class="trench-light" />
  {/if}
  {#each rails as r}
    <line x1={r.x0} x2={r.x1} y1={r.ly} y2={r.ly} stroke={r.plus ? '#d9363e' : '#2f5fd0'} stroke-width="0.09" stroke-linecap="round" opacity="0.9" />
  {/each}
  <path d={rimPath} class="rim-holes" />
  <path d={pitPath} class="holes" />
  <path d={glintPath} class="glint" />
  {#if showText}
    <g class="txt">
      {#each nums as n}
        <text x={n} y={hasRails ? 2.2 : 2.35} text-anchor="middle" font-size="0.4">{n}</text>
        <text x={n} y={hasRails ? 15.05 : 14.75} text-anchor="middle" font-size="0.4">{n}</text>
      {/each}
      {#each stripRows as y, i}
        <text x="0.62" y={y + 0.13} text-anchor="middle" font-size="0.36">{letters[i]}</text>
      {/each}
      {#if hasRails}
        <text x="0.62" y="0.14" text-anchor="middle" font-size="0.5" fill="#d9363e">+</text>
        <text x="0.62" y="1.14" text-anchor="middle" font-size="0.5" fill="#2f5fd0">-</text>
        <text x="0.62" y="16.14" text-anchor="middle" font-size="0.5" fill="#2f5fd0">-</text>
        <text x="0.62" y="17.14" text-anchor="middle" font-size="0.5" fill="#d9363e">+</text>
      {/if}
    </g>
  {/if}
  {#if selected}
    <rect x={body.x - 0.25} y={body.y - 0.25} width={body.w + 0.5} height={body.h + 0.5} rx="0.8" class="sel" />
  {/if}
</g>

<style>
  .body {
    fill: #efece3;
  }
  .rim {
    fill: none;
    stroke: #ffffff;
    stroke-opacity: 0.55;
    stroke-width: 0.06;
  }
  .edge {
    fill: none;
    stroke: #bfb9a7;
    stroke-width: 0.08;
  }
  .trench-lip {
    fill: #fbf9f3;
    stroke: #cfc9b8;
    stroke-width: 0.04;
  }
  .trench {
    fill: #d2cdbe;
  }
  .trench-shade {
    fill: #a9a392;
    opacity: 0.55;
  }
  .trench-light {
    fill: #ffffff;
    opacity: 0.35;
  }
  .rim-holes {
    fill: #ddd8c9;
    stroke: #ddd8c9;
    stroke-width: 0.08;
    stroke-linejoin: round;
  }
  .holes {
    fill: #272b33;
    stroke: #272b33;
    stroke-width: 0.1;
    stroke-linejoin: round;
  }
  .glint {
    fill: #b9c0cc;
    opacity: 0.85;
  }
  .txt text {
    font-family: var(--font);
    font-weight: 500;
    fill: #a49f92;
    pointer-events: none;
    user-select: none;
  }
  .sel {
    fill: none;
    stroke: var(--accent);
    stroke-width: 0.14;
    stroke-dasharray: 0.5 0.35;
  }
</style>
