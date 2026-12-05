<script module lang="ts">
  import { Radar } from '@lucide/svelte';
  import type { PartMeta } from './types';
  // Same limits as core/src/circuit/parts/hc_sr04.rs (integer cm, 2 to 400, default 50).
  export const part: PartMeta = {
    icon: Radar,
    body: { anchor: 'below', margin: 1 },
    inputs: [
      {
        name: 'distance_cm',
        label: 'Distance',
        min: 2,
        max: 400,
        default: 50,
        gesture: 'drag-linear',
        step: 1,
        // The slider sits between the two transducers; the rest of the PCB still moves the part.
        grab: { r: 4.2 },
        format: (v) => `${Math.round(v)} cm (echo ${((2 * Math.round(v)) / 100 / 343 * 1e6).toFixed(0)} us)`,
      },
    ],
  };
</script>

<script lang="ts">
  import type { ArtProps } from './types';
  let { pins, body, inputs, outputs }: ArtProps = $props();
  const d = $derived(Math.min(400, Math.max(2, Math.round(inputs.distance_cm ?? 50))));
  const f = $derived((d - 2) / 398);
  const bx0 = $derived(body.cx - body.w / 2);
  const by0 = $derived(body.cy - body.h / 2);
  const cy = $derived(body.cy + 1.2);
  const echo = $derived((outputs.echo ?? 0) >= 0.5);
  const tx0 = $derived(body.cx - 3.6);
  const tw = 7.2;
  const ty = $derived(cy + 1.3);
  const kx = $derived(tx0 + tw * f);
</script>

<!-- invisible frame: art bounds equal the footprint box -->
<rect x={bx0} y={by0} width={body.w} height={body.h} fill="none" />
<!-- PCB -->
<rect x={bx0} y={by0 + 1} width={body.w} height={body.h - 1} rx="1" fill="#1c5fa8" stroke="#00000077" stroke-width="0.18" />
<rect x={bx0 + 0.6} y={by0 + 1.6} width={body.w - 1.2} height={body.h - 2.2} rx="0.7" fill="none" stroke="#ffffff" stroke-opacity="0.18" stroke-width="0.12" />
<!-- header leads -->
{#each pins as p}
  <rect x={p.x - 0.45} y={p.y} width="0.9" height={by0 + 2.4 - p.y + 0.4} fill="#cfd4dc" />
{/each}
<g font-size="0.8" fill="#ffffff" opacity="0.85" text-anchor="middle">
  {#each pins as p}
    <text x={p.x} y={by0 + 3.7}>{p.name.toUpperCase()}</text>
  {/each}
</g>
<!-- two ultrasonic transducers: silver can, dark membrane -->
{#each [-1, 1] as s}
  <circle cx={body.cx + s * 11.6} cy={cy} r="7.2" fill="#c9ced6" stroke="#00000088" stroke-width="0.2" />
  <circle cx={body.cx + s * 11.6} cy={cy} r="5.9" fill="#2a2d33" stroke="#ffffff55" stroke-width="0.15" />
  <circle cx={body.cx + s * 11.6} cy={cy} r="3.4" fill="#3a3e46" />
  <circle cx={body.cx + s * 11.6} cy={cy} r="1.3" fill="#1b1d22" />
  {#if echo && s === 1}
    <circle cx={body.cx + 11.6} cy={cy} r="6.8" fill="none" stroke="#ffc23d" stroke-width="0.5" data-testid="sr04-echo" />
  {/if}
{/each}
<text x={body.cx} y={cy - 2.4} font-size="1.5" text-anchor="middle" fill="#ffffff" opacity="0.9" font-weight="700">HC-SR04</text>
<text x={body.cx} y={cy - 0.4} font-size="1.2" text-anchor="middle" fill="#ffffff" opacity="0.85" data-testid="sr04-distance" data-distance={d}>{d} cm</text>
<!-- distance slider -->
<rect x={tx0 - 0.3} y={ty - 0.3} width={tw + 0.6} height="0.6" rx="0.3" fill="#0b2a4d" stroke="#ffffff33" stroke-width="0.08" />
<rect x={tx0 - 0.3} y={ty - 0.3} width={tw * f + 0.3} height="0.6" rx="0.3" fill="#ffc23d" opacity="0.85" />
<circle cx={kx} cy={ty} r="0.7" fill="#ffc23d" stroke="#000000aa" stroke-width="0.15" data-testid="sr04-knob" data-distance={d} />
