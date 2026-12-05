<script module lang="ts">
  import { RotateCw } from '@lucide/svelte';
  import type { PartMeta } from './types';
  // `position` counts detents (integer 0..100, start 50): dragging the knob around turns it, each
  // whole step is one detent of quadrature in the simulation. The centre cap is the push button.
  export const part: PartMeta = {
    icon: RotateCw,
    body: { anchor: 'below', margin: 1 },
    inputs: [
      { name: 'pressed', label: 'Encoder button', min: 0, max: 1, default: 0, gesture: 'press', grab: { r: 2.6 } },
      {
        name: 'position',
        label: 'Encoder position',
        min: 0,
        max: 100,
        default: 50,
        gesture: 'drag-angle',
        step: 1,
        grab: { r: 8.2 },
        format: (v) => {
          const n = Math.round(v) - 50;
          return n === 0 ? 'centre' : `${Math.abs(n)} detent${Math.abs(n) === 1 ? '' : 's'} ${n > 0 ? 'clockwise' : 'counter-clockwise'}`;
        },
      },
    ],
  };
</script>

<script lang="ts">
  import type { ArtProps } from './types';
  let { pins, body, inputs, outputs }: ArtProps = $props();
  const pos = $derived(Math.round(inputs.position ?? 50));
  const detents = $derived(Math.max(1, outputs.detents ?? 20));
  const rot = $derived(((pos - 50) * 360) / detents);
  const pressed = $derived((inputs.pressed ?? 0) >= 0.5);
  const bx0 = $derived(body.cx - body.w / 2);
  const by0 = $derived(body.cy - body.h / 2);
  const cx = $derived(body.cx);
  const cy = $derived(body.cy + 1.4);
  const TICKS = $derived(Array.from({ length: Math.min(detents, 36) }, (_, i) => (i * 360) / Math.min(detents, 36)));
</script>

<!-- invisible frame: art bounds equal the footprint box -->
<rect x={bx0} y={by0} width={body.w} height={body.h} fill="none" />
<rect x={bx0} y={by0 + 1} width={body.w} height={body.h - 1} rx="1" fill="#1f6b4a" stroke="#00000077" stroke-width="0.18" />
{#each pins as p}
  <rect x={p.x - 0.45} y={p.y} width="0.9" height={by0 + 2.4 - p.y + 0.4} fill="#cfd4dc" />
{/each}
<g font-size="1" fill="#ffffff" opacity="0.85" text-anchor="middle">
  {#each pins as p}
    <text x={p.x} y={by0 + 3.6}>{p.name.toUpperCase()}</text>
  {/each}
</g>
<!-- metal housing under the knob -->
<rect x={cx - 6.6} y={cy - 6.6} width="13.2" height="13.2" rx="1" fill="#aab0bb" stroke="#00000066" stroke-width="0.15" />
<!-- knob: turns with the position; detent marks on the rim -->
<g transform={`rotate(${rot} ${cx} ${cy})`} data-testid="encoder-knob" data-position={pos} data-rotation={rot.toFixed(1)}>
  <circle {cx} {cy} r="5.6" fill="#2b2f37" stroke="#000000aa" stroke-width="0.2" />
  <circle {cx} {cy} r="4.9" fill="#3a404c" />
  {#each TICKS as a}
    <line x1={cx} y1={cy - 5.5} x2={cx} y2={cy - 4.7} stroke="#e6e9ee" stroke-width="0.22" transform={`rotate(${a} ${cx} ${cy})`} />
  {/each}
  <circle cx={cx} cy={cy - 3.4} r="0.55" fill="#ffc23d" />
</g>
<circle {cx} {cy} r={pressed ? 2.0 : 2.3} fill="#566073" stroke="#00000066" stroke-width="0.15" data-testid="encoder-cap" data-pressed={pressed} />
