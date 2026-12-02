<script module lang="ts">
  import { SlidersHorizontal } from '@lucide/svelte';
  import type { PartMeta } from './types';
  /** Half travel (mm) of the knob along the slot. */
  const TRAVEL = 4.2;
  export const part: PartMeta = {
    icon: SlidersHorizontal,
    // Like the potentiometer: the body hangs below the pin row.
    body: { anchor: 'below', margin: 0.9 },
    inputs: [
      {
        name: 'position',
        label: 'Slide position',
        min: 0,
        max: 1,
        default: 0.5,
        gesture: 'drag-linear',
        // The whole slot band slides; the two outer ends of the body still move the part.
        grab: { r: 5.0 },
        format: (v) => `${(v * 5).toFixed(2)} V (${Math.round(v * 100)}%)`,
      },
    ],
  };
</script>

<script lang="ts">
  import type { ArtProps } from './types';
  let { body, inputs }: ArtProps = $props();
  const pos = $derived(Math.min(1, Math.max(0, inputs.position ?? 0.5)));
  const bx0 = $derived(body.cx - body.w / 2);
  const by0 = $derived(body.cy - body.h / 2);
  const kx = $derived(body.cx + (pos * 2 - 1) * TRAVEL);
  const ticks = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10];
</script>

<rect x={bx0} y={by0} width={body.w} height={body.h} rx="0.6" fill="#2a2e37" stroke="#00000088" stroke-width="0.15" />
<rect x={bx0 + 0.5} y={by0 + 0.5} width={body.w - 1} height={body.h - 1} rx="0.4" fill="#aab1bd" />
<!-- scale marks -->
{#each ticks as i}
  <line x1={body.cx - TRAVEL + (i * 2 * TRAVEL) / 10} y1={by0 + body.h - 0.8} x2={body.cx - TRAVEL + (i * 2 * TRAVEL) / 10} y2={by0 + body.h - (i % 5 === 0 ? 1.55 : 1.25)} stroke="#2a2e37" stroke-width="0.14" />
{/each}
<!-- slot -->
<rect x={body.cx - TRAVEL - 0.45} y={body.cy - 0.4} width={TRAVEL * 2 + 0.9} height="0.8" rx="0.4" fill="#0e1014" />
<!-- knob -->
<g data-testid="slide-knob" data-position={pos.toFixed(2)}>
  <rect x={kx - 1.15} y={body.cy - 1.45} width="2.3" height="2.9" rx="0.45" fill="#15171c" stroke="#00000099" stroke-width="0.12" />
  <rect x={kx - 1.15} y={body.cy - 1.45} width="2.3" height="0.6" rx="0.3" fill="#ffffff" opacity="0.16" />
  <line x1={kx - 0.55} y1={body.cy - 0.5} x2={kx + 0.55} y2={body.cy - 0.5} stroke="#3b404b" stroke-width="0.14" />
  <line x1={kx - 0.55} y1={body.cy + 0.5} x2={kx + 0.55} y2={body.cy + 0.5} stroke="#3b404b" stroke-width="0.14" />
  <line x1={kx} y1={body.cy - 1.2} x2={kx} y2={body.cy + 1.2} stroke="#f2f6f7" stroke-width="0.22" stroke-linecap="round" />
</g>
