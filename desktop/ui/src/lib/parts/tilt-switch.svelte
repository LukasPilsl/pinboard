<script module lang="ts">
  import { Rotate3d } from '@lucide/svelte';
  import type { PartMeta } from './types';
  export const part: PartMeta = {
    icon: Rotate3d,
    // Click flips the part between upright (open) and tipped (closed); only while the simulation runs.
    inputs: [{ name: 'tilt', label: 'Tilt switch', min: 0, max: 1, default: 0, gesture: 'toggle', format: (v) => (v >= 0.5 ? 'tilted (closed)' : 'upright (open)') }],
  };
</script>

<script lang="ts">
  import type { ArtProps } from './types';
  let { pins, body, inputs }: ArtProps = $props();
  const closed = $derived((inputs.tilt ?? 0) >= 0.5);
  const bx0 = $derived(body.cx - body.w / 2);
  const by0 = $derived(body.cy - body.h / 2);
  // Capsule lies along x between the two contact blades (at the pins); the ball rests at the
  // contact end when tipped (bridges both blades) and rolls to the far end when upright.
  const capX0 = $derived(bx0 + 0.9);
  const capX1 = $derived(bx0 + body.w - 0.9);
  const ballX = $derived(closed ? pins[0].x + 1.27 : capX1 - 1.1);
</script>

<rect x={bx0} y={by0} width={body.w} height={body.h} rx="0.7" fill="#4a5568" stroke="#00000066" stroke-width="0.15" />
<!-- glass capsule -->
<rect x={capX0} y={body.cy - 1.45} width={capX1 - capX0} height="2.9" rx="1.45" fill="#d8e6ee" fill-opacity="0.82" stroke="#00000055" stroke-width="0.14" />
<!-- contact blades behind the ball -->
{#each pins as p}
  <rect x={p.x - 0.28} y={body.cy - 1.0} width="0.56" height="2.0" rx="0.2" fill="#b98a3a" />
{/each}
<circle cx={ballX} cy={body.cy + 0.15} r="0.95" fill="#9aa3b0" stroke="#00000088" stroke-width="0.14" data-testid="tilt-ball" data-closed={closed} />
<circle cx={ballX - 0.3} cy={body.cy - 0.25} r="0.3" fill="#ffffff" opacity="0.7" />
<rect x={capX0 + 0.5} y={body.cy - 1.15} width={capX1 - capX0 - 1.0} height="0.35" rx="0.17" fill="#ffffff" opacity="0.35" />
