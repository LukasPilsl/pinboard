<script module lang="ts">
  import { Gauge } from '@lucide/svelte';
  import type { PartMeta } from './types';
  // TO-220 linear regulator (LM7805): same package as the power MOSFETs, front view above the pin row.
  export const part: PartMeta = { icon: Gauge, body: { anchor: 'below', margin: 15.8 } };
</script>

<script lang="ts">
  import { PKG, to220 } from './to-package';
  import type { ArtProps } from './types';
  let { pins, body, outputs }: ArtProps = $props();
  const b = $derived(to220(pins));
  const bx0 = $derived(body.cx - body.w / 2);
  const by0 = $derived(body.cy - body.h / 2);
  const out = $derived(outputs.out_volts);
</script>

<rect x={bx0} y={by0} width={body.w} height={body.h} fill="none" pointer-events="none" />
<g data-testid="regulator-art" data-out-volts={out === undefined ? '' : out.toFixed(3)}>
  {#each b.legs as l}
    <line x1={l.x} y1={l.y0} x2={l.x} y2={l.y1} stroke={PKG.steel} stroke-width="0.8" stroke-linecap="butt" />
  {/each}
  <rect x={b.x0 + 0.1} y={b.tabTop} width={b.w - 0.2} height={b.tabH + 0.4} rx="0.5" fill={PKG.tab} stroke="#00000066" stroke-width="0.16" />
  <rect x={b.x0 + 0.5} y={b.tabTop + 0.35} width={b.w - 1.0} height="0.7" rx="0.3" fill={PKG.tabHi} opacity="0.7" />
  <circle cx={b.cx} cy={b.holeY} r="1.7" fill={PKG.tabHole} stroke="#00000088" stroke-width="0.14" />
  <rect x={b.x0} y={b.bodyTop} width={b.w} height={b.bodyH} rx="0.5" fill={PKG.plastic} stroke={PKG.rim} stroke-width="0.18" />
  <rect x={b.x0 + 0.4} y={b.bodyTop + 0.35} width={b.w - 0.8} height="0.5" rx="0.25" fill="#ffffff" opacity="0.1" />
  <text x={b.cx} y={b.bodyTop + 3.3} font-size="1.9" font-weight="700" text-anchor="middle" fill={PKG.print} font-family="system-ui, sans-serif" letter-spacing="0.1">LM7805</text>
  <text x={b.cx} y={b.bodyTop + 5.4} font-size="1.25" font-weight="600" text-anchor="middle" fill={PKG.printDim} font-family="system-ui, sans-serif">5V · 1A</text>
  <text x={b.cx} y={b.bodyTop + 7.2} font-size="1.0" font-weight="600" text-anchor="middle" fill={PKG.printDim} font-family="system-ui, sans-serif" letter-spacing="0.3">IN GND OUT</text>
</g>
