<script module lang="ts">
  import { CircleDot } from '@lucide/svelte';
  import type { PartMeta } from './types';
  /** Radius (mm) of the knob: the grab region and the drawn knob ring. */
  const KNOB_R = 3.3;
  export const part: PartMeta = {
    icon: CircleDot,
    // The body hangs below the pin row: its top edge sits 0.9 mm above the pins.
    body: { anchor: 'below', margin: 0.9 },
    inputs: [
      {
        name: 'position',
        label: 'Potentiometer position',
        min: 0,
        max: 1,
        default: 0.5,
        gesture: 'drag-angle',
        grab: { r: KNOB_R },
        format: (v) => `${(v * 5).toFixed(2)} V (${Math.round(v * 100)}%)`,
      },
    ],
  };
</script>

<script lang="ts">
  import type { ArtProps } from './types';
  let { body, inputs }: ArtProps = $props();
  const knob = $derived(inputs.position ?? 0.5);
  const ang = $derived(-135 + 270 * knob);
  const bx0 = $derived(body.cx - body.w / 2);
  const by0 = $derived(body.cy - body.h / 2);
</script>

<rect x={bx0} y={by0} width={body.w} height={body.h} rx="0.8" fill="#2f6fb5" stroke="#00000066" stroke-width="0.15" />
<circle cx={body.cx} cy={body.cy} r={KNOB_R} fill="#d9dde4" stroke="#00000066" stroke-width="0.18" data-testid="pot-knob-ring" />
<circle cx={body.cx} cy={body.cy} r={KNOB_R - 0.8} fill="#b4bac6" />
<g transform={`rotate(${ang} ${body.cx} ${body.cy})`} data-testid="pot-knob" data-knob={knob.toFixed(2)}>
  <line x1={body.cx} y1={body.cy} x2={body.cx} y2={body.cy - 2.3} stroke="#1c1d22" stroke-width="0.6" stroke-linecap="round" />
</g>
