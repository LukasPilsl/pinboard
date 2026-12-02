<script module lang="ts">
  import { ToggleLeft } from '@lucide/svelte';
  import type { PartMeta } from './types';
  export const part: PartMeta = {
    icon: ToggleLeft,
    inputs: [
      {
        name: 'position',
        label: 'Slide switch',
        min: 0,
        max: 1,
        default: 0,
        gesture: 'drag-linear',
        step: 1,
        grab: { r: 2.3 },
        // Engine threshold is 0.5: below joins com to a, the rest joins com to b.
        format: (v) => (v >= 0.5 ? 'com to b' : 'com to a'),
      },
    ],
  };
</script>

<script lang="ts">
  import type { ArtProps } from './types';
  let { body, inputs }: ArtProps = $props();
  const C = { shell: '#2b3039', shellHi: '#454c59', frame: '#c4cad4', slot: '#0f1217', knob: '#e9ecf1', ridge: '#7b8493', dot: '#e8a23a' };
  const pos = $derived((inputs.position ?? 0) >= 0.5 ? 1 : 0);
  const bx0 = $derived(body.cx - body.w / 2);
  const by0 = $derived(body.cy - body.h / 2);
  // The knob sits over pin a or pin b; the body centre is the middle pin `a`.
  const kx = $derived(body.cx + (pos ? 1.27 : -1.27));
</script>

<rect x={bx0} y={by0} width={body.w} height={body.h} rx="0.8" fill={C.shell} stroke="#00000088" stroke-width="0.15" />
<rect x={bx0 + 0.25} y={by0 + 0.25} width={body.w - 0.5} height="0.55" rx="0.27" fill={C.shellHi} opacity="0.55" />
<!-- metal frame with slot -->
<rect x={bx0 + 0.6} y={body.cy - 1.45} width={body.w - 1.2} height="2.9" rx="0.5" fill={C.frame} stroke="#00000055" stroke-width="0.12" />
<rect x={body.cx - 3.0} y={body.cy - 0.6} width="6.0" height="1.2" rx="0.6" fill={C.slot} />
<!-- position marks -->
<circle cx={body.cx - 1.27} cy={body.cy + 1.95} r="0.22" fill={pos ? '#6b7383' : C.dot} />
<circle cx={body.cx + 1.27} cy={body.cy + 1.95} r="0.22" fill={pos ? C.dot : '#6b7383'} />
<!-- sliding knob -->
<g data-testid="switch-knob" data-pos={pos} transform={`translate(${kx} ${body.cy})`}>
  <rect x="-1.15" y="-1.0" width="2.3" height="2.0" rx="0.45" fill="#00000055" transform="translate(0.12 0.2)" />
  <rect x="-1.15" y="-1.0" width="2.3" height="2.0" rx="0.45" fill={C.knob} stroke="#00000066" stroke-width="0.12" />
  {#each [-0.6, -0.2, 0.2, 0.6] as x}
    <line x1={x} y1="-0.7" x2={x} y2="0.7" stroke={C.ridge} stroke-width="0.12" />
  {/each}
</g>
