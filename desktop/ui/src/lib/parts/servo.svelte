<script module lang="ts">
  import { Cog } from '@lucide/svelte';
  import type { PartMeta } from './types';
  // The servo body hangs below the three-pin header; the horn turns with the `angle` output.
  export const part: PartMeta = { icon: Cog, body: { anchor: 'below', margin: 1 } };
</script>

<script lang="ts">
  import type { ArtProps } from './types';
  let { pins, body, outputs }: ArtProps = $props();
  // Angle from the simulation (0..180 deg, 90 = straight up); 90 before the first report.
  const angle = $derived(Math.min(180, Math.max(0, outputs.angle ?? 90)));
  const bx0 = $derived(body.cx - body.w / 2);
  const by0 = $derived(body.cy - body.h / 2);
  const sx = $derived(body.cx);
  const sy = $derived(body.cy + 1.6);
  const WIRE = ['#6a4a35', '#d33a3a', '#e8863a']; // pin order gnd brown, vcc red, signal orange
  const bodyY = $derived(by0 + 3.2);
  const bodyH = $derived(body.h - 3.2);
</script>

<!-- invisible frame: art bounds equal the footprint box -->
<rect x={bx0} y={by0} width={body.w} height={body.h} fill="none" />
<!-- leads from the header pins into the case -->
{#each pins as p, i}
  <path d={`M ${p.x} ${p.y} L ${p.x} ${by0 + 1.5} L ${sx - 2 + i * 2} ${bodyY}`} fill="none" stroke={WIRE[i] ?? '#999'} stroke-width="0.7" stroke-linecap="round" />
{/each}
<!-- mounting ears and case (SG90: blue-grey plastic) -->
<rect x={bx0} y={bodyY + bodyH * 0.55} width={body.w} height="1.8" rx="0.4" fill="#2f6fb5" stroke="#00000066" stroke-width="0.15" />
<rect x={bx0 + 3.2} y={bodyY} width={body.w - 6.4} height={bodyH} rx="1" fill="#3b82d0" stroke="#00000066" stroke-width="0.15" />
<rect x={bx0 + 4.0} y={bodyY + 0.6} width={body.w - 8.0} height="1.1" rx="0.5" fill="#ffffff" opacity="0.22" />
<circle cx={bx0 + 1.4} cy={bodyY + bodyH * 0.55 + 0.9} r="0.55" fill="#1b2a40" />
<circle cx={bx0 + body.w - 1.4} cy={bodyY + bodyH * 0.55 + 0.9} r="0.55" fill="#1b2a40" />
<text x={sx - 7} y={bodyY + bodyH - 1.2} font-size="1.7" fill="#ffffff" opacity="0.8" font-weight="600">SG90</text>
<!-- shaft boss -->
<circle cx={sx} cy={sy} r="3.3" fill="#2a64a8" stroke="#00000066" stroke-width="0.15" />
<!-- horn: drawn pointing right (180 deg), rotated to the angle; 90 deg points up -->
<g transform={`rotate(${angle - 180} ${sx} ${sy})`} data-testid="servo-horn" data-angle={angle.toFixed(1)}>
  <path d={`M ${sx} ${sy - 1.2} L ${sx + 6.2} ${sy - 0.65} A 0.65 0.65 0 0 1 ${sx + 6.2} ${sy + 0.65} L ${sx} ${sy + 1.2} Z`} fill="#f2f4f8" stroke="#00000066" stroke-width="0.15" stroke-linejoin="round" />
  <circle cx={sx + 5.6} cy={sy} r="0.28" fill="#6c7380" />
  <circle cx={sx + 4.2} cy={sy} r="0.28" fill="#6c7380" />
  <circle cx={sx} cy={sy} r="1.5" fill="#f2f4f8" stroke="#00000066" stroke-width="0.15" />
  <circle cx={sx} cy={sy} r="0.5" fill="#6c7380" />
</g>
