<script lang="ts">
  // One breadboard, drawn in cell units (1 cell = 2.54 mm) inside a group that applies origin and rotation.
  import { PITCH } from '../../circuit/geometry';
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

  /** All holes as one path of small rounded squares (830 elements would be slow as DOM nodes). */
  const S = 0.34;
  const holePath = $derived(layout.holes.map((x) => `M${x.x - S / 2} ${x.y - S / 2}h${S}v${S}h${-S}z`).join(''));

  // Power rail stripes, one per rail segment.
  const rails = $derived.by(() => {
    const seg = new Map<string, { x0: number; x1: number; y: number; plus: boolean; top: boolean }>();
    for (const x of layout.holes) {
      if (!x.net.startsWith('r')) continue;
      const cur = seg.get(x.net);
      if (cur) {
        cur.x0 = Math.min(cur.x0, x.x);
        cur.x1 = Math.max(cur.x1, x.x);
      } else seg.set(x.net, { x0: x.x, x1: x.x, y: x.y, plus: x.id[1] === '+', top: x.id[0] === 'T' });
    }
    return [...seg.values()].map((s) => ({
      ...s,
      ly: s.plus ? (s.top ? s.y - 0.4 : s.y + 0.4) : s.top ? s.y + 0.4 : s.y - 0.4,
    }));
  });

  // Column numbers in the centre channel every five rows; letters on the left edge.
  const nums = $derived.by(() => {
    const out: number[] = [];
    for (let r = 1; r <= layout.rows; r++) if (r === 1 || r % 5 === 0) out.push(r);
    return out;
  });
  const stripRows = $derived(layout.rows > 0 ? [3, 4, 5, 6, 7, 10, 11, 12, 13, 14] : []);
  const letters = 'abcdefghij';
  const showText = $derived(k * PITCH >= 11);
  const tint = $derived(ghost === 'bad' ? '#e5484d' : ghost === 'ok' ? '#5b5bf0' : null);
</script>

<g
  class="bb"
  data-testid={ghost ? 'breadboard-ghost' : 'breadboard'}
  data-bb={bb.id}
  data-preset={bb.preset}
  data-rot={bb.rot}
  opacity={ghost ? 0.72 : 1}
  transform={`translate(${bb.x * PITCH} ${bb.y * PITCH}) scale(${PITCH}) ${matrix}`}
>
  <rect x={body.x} y={body.y} width={body.w} height={body.h} rx="0.6" class="body" filter={ghost ? undefined : 'url(#bb-shadow)'} />
  <rect x={body.x} y={body.y} width={body.w} height={body.h} rx="0.6" class="edge" />
  {#if tint}
    <rect x={body.x} y={body.y} width={body.w} height={body.h} rx="0.6" fill={tint} opacity="0.18" stroke={tint} stroke-width="0.12" />
  {/if}
  {#if hasRails || layout.rows}
    <!-- centre channel -->
    <rect x={body.x + 0.15} y="8.05" width={body.w - 0.3} height="1.9" rx="0.3" class="channel" />
  {/if}
  {#each rails as r}
    <line x1={r.x0 - 0.3} x2={r.x1 + 0.3} y1={r.ly} y2={r.ly} stroke={r.plus ? '#e5484d' : '#3e63dd'} stroke-width="0.11" stroke-linecap="round" opacity="0.85" />
  {/each}
  <path d={holePath} class="holes" />
  {#if showText}
    <g class="txt">
      {#each nums as n}
        <text x={n} y="9.12" text-anchor="middle" font-size="0.62">{n}</text>
      {/each}
      {#each stripRows as y, i}
        <text x="0.62" y={y + 0.15} text-anchor="middle" font-size="0.42">{letters[i]}</text>
      {/each}
      {#if hasRails}
        <text x="0.62" y="0.15" text-anchor="middle" font-size="0.5" fill="#e5484d">+</text>
        <text x="0.62" y="1.15" text-anchor="middle" font-size="0.5" fill="#3e63dd">-</text>
        <text x="0.62" y="16.15" text-anchor="middle" font-size="0.5" fill="#3e63dd">-</text>
        <text x="0.62" y="17.15" text-anchor="middle" font-size="0.5" fill="#e5484d">+</text>
      {/if}
    </g>
  {/if}
  {#if selected}
    <rect x={body.x - 0.25} y={body.y - 0.25} width={body.w + 0.5} height={body.h + 0.5} rx="0.8" class="sel" />
  {/if}
</g>

<style>
  .body {
    fill: #ebe8df;
  }
  .edge {
    fill: none;
    stroke: #c9c4b6;
    stroke-width: 0.1;
  }
  .channel {
    fill: #d9d5c8;
    stroke: #c3beaf;
    stroke-width: 0.06;
  }
  .holes {
    fill: #3a3f4b;
  }
  .txt text {
    font-family: var(--font);
    font-weight: 600;
    fill: #8b877b;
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
