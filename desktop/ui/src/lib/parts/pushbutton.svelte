<script module lang="ts">
  import { CircleDot } from '@lucide/svelte';
  import type { PartMeta } from './types';
  export const part: PartMeta = {
    icon: CircleDot,
    inputs: [
      { name: 'pressed', label: 'Pushbutton', min: 0, max: 1, default: 0, gesture: 'press' },
      // Contact bounce (K5), off by default: inspector slider only, never grabbed on the canvas.
      {
        name: 'bounce_ms',
        label: 'Contact bounce',
        min: 0,
        max: 50,
        default: 0,
        gesture: 'drag-linear',
        step: 1,
        grab: { r: -1 },
        format: (v) => (Math.round(v) > 0 ? `${Math.round(v)} ms chatter` : 'off'),
      },
    ],
  };
</script>

<script lang="ts">
  import { PART_FILL } from '../components/canvas/artStyle';
  import type { ArtProps } from './types';
  let { pins, body, inputs }: ArtProps = $props();
  const pressed = $derived((inputs.pressed ?? 0) >= 0.5);
  const bx0 = $derived(body.cx - body.w / 2);
  const by0 = $derived(body.cy - body.h / 2);
</script>

<rect x={bx0} y={by0} width={body.w} height={body.h} rx="0.7" fill={PART_FILL.chip_black} stroke="#00000066" stroke-width="0.15" />
<!-- solder pads under each leg -->
{#each pins as p}
  <rect x={p.x - 0.5} y={p.y - 0.5} width="1" height="1" rx="0.15" fill="#cfd4dc" />
{/each}
<circle cx={body.cx} cy={body.cy} r={pressed ? 1.8 : 2.05} fill="#3a404c" stroke="#00000055" stroke-width="0.15" />
<circle cx={body.cx - 0.2} cy={body.cy - 0.25} r={pressed ? 1.15 : 1.35} fill={pressed ? '#e8a23a' : '#566073'} />
<circle cx={body.cx - 0.6} cy={body.cy - 0.7} r="0.5" fill="#ffffff" opacity="0.35" />
