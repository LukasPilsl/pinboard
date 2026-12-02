<script module lang="ts">
  import { Sun } from '@lucide/svelte';
  import type { PartMeta } from './types';
  /** Same axis as core `circuit/parts/ldr.rs`: 0.01 .. 10000 lux, log scale. */
  const lux = (v: number) => 10 ** (-2 + 6 * v);
  const fmtLux = (v: number) => {
    const l = lux(v);
    return `${l < 1 ? l.toFixed(2) : l < 100 ? l.toFixed(1) : Math.round(l)} lux`;
  };
  export const part: PartMeta = {
    icon: Sun,
    inputs: [
      {
        name: 'light',
        label: 'Light level',
        min: 0,
        max: 1,
        default: 0.5,
        gesture: 'drag-linear',
        // Only the disc face adjusts the light; the rim and corners still move the part.
        grab: { r: 2.0 },
        format: fmtLux,
      },
    ],
  };
</script>

<script lang="ts">
  import type { ArtProps } from './types';
  let { body, inputs }: ArtProps = $props();
  const light = $derived(Math.min(1, Math.max(0, inputs.light ?? 0.5)));
  const bx0 = $derived(body.cx - body.w / 2);
  const by0 = $derived(body.cy - body.h / 2);
  const R = 3.0;
  // Serpentine CdS track between two silver electrodes, in disc-centred coordinates.
  const track = 'M -1.99 -1.6 H 1.99 V -0.8 H -1.99 V 0 H 1.99 V 0.8 H -1.99 V 1.6 H 1.99';
</script>

<!-- the body box (art bounds = hit box) -->
<rect x={bx0} y={by0} width={body.w} height={body.h} fill="none" pointer-events="none" />
<g transform={`translate(${body.cx} ${body.cy})`} data-testid="ldr-art" data-light={light.toFixed(2)}>
  <!-- ceramic rim, face, track -->
  <circle r={R} fill="#b98a4e" stroke="#00000066" stroke-width="0.15" />
  <circle r={R - 0.3} fill="#e6d09b" />
  <path d={track} fill="none" stroke="#7a3b22" stroke-width="0.42" stroke-linejoin="round" />
  <rect x="-2.35" y="-1.95" width="0.7" height="3.9" rx="0.2" fill="#c9ced6" stroke="#00000044" stroke-width="0.1" />
  <rect x="1.65" y="-1.95" width="0.7" height="3.9" rx="0.2" fill="#c9ced6" stroke="#00000044" stroke-width="0.1" />
  <!-- light falling on the face -->
  <circle r={R - 0.3} fill="#fff6c2" opacity={light * 0.45} />
  <path d="M -2.1 -1.9 A 2.7 2.7 0 0 1 0.6 -2.6" fill="none" stroke="#ffffff" stroke-width="0.35" stroke-linecap="round" opacity="0.5" />
</g>
