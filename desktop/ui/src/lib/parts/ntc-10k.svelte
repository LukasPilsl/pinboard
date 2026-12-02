<script module lang="ts">
  import { Thermometer } from '@lucide/svelte';
  import type { PartMeta } from './types';
  /** Same axis as core `circuit/parts/ntc.rs`: slider 0..1 is -20..120 degC. */
  const celsius = (v: number) => -20 + 140 * v;
  export const part: PartMeta = {
    icon: Thermometer,
    inputs: [
      {
        name: 'temperature',
        label: 'Temperature',
        min: 0,
        max: 1,
        default: 45 / 140,
        gesture: 'drag-linear',
        // The bead adjusts the temperature; the rim of the box still moves the part.
        grab: { r: 1.3 },
        format: (v) => `${celsius(v).toFixed(1)} °C`,
      },
    ],
  };
</script>

<script lang="ts">
  import type { ArtProps } from './types';
  let { body, pins, inputs }: ArtProps = $props();
  const t = $derived(Math.min(1, Math.max(0, inputs.temperature ?? 45 / 140)));
  const bx0 = $derived(body.cx - body.w / 2);
  const by0 = $derived(body.cy - body.h / 2);
  // Heat tint: cold = blue, hot = red, nothing near room temperature.
  const warm = $derived(Math.max(0, (t - 0.32) / 0.68));
  const cold = $derived(Math.max(0, (0.32 - t) / 0.32));
</script>

<rect x={bx0} y={by0} width={body.w} height={body.h} fill="none" pointer-events="none" />
<g data-testid="ntc-art" data-temperature={t.toFixed(2)}>
  <!-- leads run from the pins out of the bottom of the box -->
  {#each pins as p}
    <line x1={p.x} y1={p.y} x2={p.x} y2={by0 + body.h} stroke="#b9bfca" stroke-width="0.5" stroke-linecap="round" />
  {/each}
  <!-- epoxy bead -->
  <ellipse cx={body.cx} cy={body.cy - 0.35} rx="2.15" ry="2.1" fill="#1d2f66" stroke="#00000077" stroke-width="0.15" />
  <ellipse cx={body.cx} cy={body.cy - 0.35} rx="2.15" ry="2.1" fill="#e5484d" opacity={warm * 0.4} />
  <ellipse cx={body.cx} cy={body.cy - 0.35} rx="2.15" ry="2.1" fill="#5ab4ff" opacity={cold * 0.35} />
  <ellipse cx={body.cx - 0.7} cy={body.cy - 1.2} rx="0.75" ry="0.5" fill="#ffffff" opacity="0.4" transform={`rotate(-30 ${body.cx - 0.7} ${body.cy - 1.2})`} />
  <ellipse cx={body.cx + 0.9} cy={body.cy + 0.55} rx="0.35" ry="0.5" fill="#000000" opacity="0.28" />
</g>
