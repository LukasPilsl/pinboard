<script module lang="ts">
  import { Cog } from '@lucide/svelte';
  import type { PartMeta } from './types';
  /** Radius (mm) of the brass screw: the grab region and the drawn screw head. */
  const SCREW_R = 1.9;
  export const part: PartMeta = {
    icon: Cog,
    // Like the potentiometer: the body hangs below the pin row.
    body: { anchor: 'below', margin: 0.9 },
    inputs: [
      {
        name: 'position',
        label: 'Trimmer position',
        min: 0,
        max: 1,
        default: 0.5,
        gesture: 'drag-angle',
        grab: { r: SCREW_R },
        format: (v) => `${(v * 5).toFixed(2)} V (${Math.round(v * 100)}%)`,
      },
    ],
  };
</script>

<script lang="ts">
  import type { ArtProps } from './types';
  let { body, inputs }: ArtProps = $props();
  const pos = $derived(inputs.position ?? 0.5);
  // A multi-turn screw: the full range is 3 turns.
  const ang = $derived(pos * 3 * 360);
  const bx0 = $derived(body.cx - body.w / 2);
  const by0 = $derived(body.cy - body.h / 2);
</script>

<rect x={bx0} y={by0} width={body.w} height={body.h} rx="0.5" fill="#2b66b8" stroke="#00000066" stroke-width="0.15" />
<rect x={bx0 + 0.25} y={by0 + 0.25} width={body.w - 0.5} height="0.55" rx="0.27" fill="#ffffff" opacity="0.22" />
<!-- end stop and printed code -->
<rect x={bx0 + 0.4} y={body.cy - 1.2} width="0.9" height="2.4" rx="0.3" fill="#f4f6fa" />
<text x={body.cx + 3.25} y={body.cy + 0.45} text-anchor="middle" font-size="1.35" font-weight="700" fill="#ffffff" font-family="ui-monospace, monospace">103</text>
<!-- brass screw -->
<circle cx={body.cx} cy={body.cy} r={SCREW_R} fill="#c9a24a" stroke="#00000077" stroke-width="0.15" data-testid="trimmer-screw-ring" />
<circle cx={body.cx} cy={body.cy} r={SCREW_R - 0.35} fill="#e0bf6a" />
<g transform={`rotate(${ang} ${body.cx} ${body.cy})`} data-testid="trimmer-screw" data-position={pos.toFixed(2)}>
  <line x1={body.cx - SCREW_R + 0.5} y1={body.cy} x2={body.cx + SCREW_R - 0.5} y2={body.cy} stroke="#4a3a14" stroke-width="0.5" stroke-linecap="round" />
</g>
