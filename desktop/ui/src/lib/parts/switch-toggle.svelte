<script module lang="ts">
  import { ToggleRight } from '@lucide/svelte';
  import type { PartMeta } from './types';
  export const part: PartMeta = {
    icon: ToggleRight,
    inputs: [
      {
        name: 'position',
        label: 'Toggle switch',
        min: 0,
        max: 1,
        default: 0,
        gesture: 'toggle',
        format: (v) => (v >= 0.5 ? 'Closed (on)' : 'Open (off)'),
      },
    ],
  };
</script>

<script lang="ts">
  import type { ArtProps } from './types';
  let { pins, body, inputs }: ArtProps = $props();
  // Palette of this part only.
  const C = { frame: '#9aa3b2', plate: '#7f8999', nut: '#b4bcc9', lever: '#dfe4ec', leverDark: '#8b94a3', lug: '#d6dbe3', mark: '#2b303a', on: '#2e9e5b' };
  const on = $derived((inputs.position ?? 0) >= 0.5);
  const bx0 = $derived(body.cx - body.w / 2);
  const by0 = $derived(body.cy - body.h / 2);
  // Lever lies along the pin row: toward pin `b` when closed, toward pin `a` when open.
  const ang = $derived(on ? 90 : -90);
  const hex = $derived([0, 1, 2, 3, 4, 5].map((i) => `${body.cx + 1.7 * Math.cos((i * Math.PI) / 3)},${body.cy + 1.7 * Math.sin((i * Math.PI) / 3)}`).join(' '));
</script>

<rect x={bx0} y={by0} width={body.w} height={body.h} rx="0.8" fill={C.frame} stroke="#00000066" stroke-width="0.15" />
<rect x={bx0 + 0.25} y={by0 + 0.25} width={body.w - 0.5} height="0.6" rx="0.3" fill="#ffffff" opacity="0.3" />
<rect x={bx0 + 0.5} y={by0 + 1.1} width={body.w - 1} height={body.h - 2.2} rx="0.5" fill={C.plate} opacity="0.55" />
<!-- solder lugs under each leg -->
{#each pins as p}
  <rect x={p.x - 0.75} y={p.y - 0.75} width="1.5" height="1.5" rx="0.25" fill={C.lug} stroke="#00000044" stroke-width="0.12" />
{/each}
<text x={body.cx - 3.0} y={by0 + 0.4} font-size="0.8" text-anchor="middle" fill={C.mark} opacity="0.7" font-weight="600" dominant-baseline="hanging">OFF</text>
<text x={body.cx + 3.0} y={by0 + 0.4} font-size="0.8" text-anchor="middle" fill={C.mark} opacity="0.7" font-weight="600" dominant-baseline="hanging">ON</text>
<!-- hex nut and bushing -->
<polygon points={hex} fill={C.nut} stroke="#00000066" stroke-width="0.15" />
<circle cx={body.cx} cy={body.cy} r="1.05" fill={C.leverDark} stroke="#00000055" stroke-width="0.12" />
<!-- lever: flips about the bushing -->
<g transform={`rotate(${ang} ${body.cx} ${body.cy})`} data-testid="switch-lever" data-on={on}>
  <line x1={body.cx} y1={body.cy} x2={body.cx} y2={body.cy - 2.5} stroke="#00000055" stroke-width="1" stroke-linecap="round" transform="translate(0.15 0.18)" />
  <line x1={body.cx} y1={body.cy} x2={body.cx} y2={body.cy - 2.5} stroke={C.lever} stroke-width="0.85" stroke-linecap="round" />
  <circle cx={body.cx} cy={body.cy - 2.5} r="0.62" fill={C.lever} stroke="#00000066" stroke-width="0.12" />
  <circle cx={body.cx - 0.15} cy={body.cy - 2.65} r="0.2" fill="#fff" opacity="0.8" />
</g>
<circle cx={body.cx} cy={body.cy} r="0.35" fill={on ? C.on : '#4b5363'} />
