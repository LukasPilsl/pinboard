<script module lang="ts">
  import { Palette } from '@lucide/svelte';
  import type { PartMeta } from './types';
  export const part: PartMeta = { icon: Palette, halo: true };
</script>

<script lang="ts">
  import type { ArtProps } from './types';
  let { body, pins, outputs, id, layer }: ArtProps = $props();

  // Additive mix of the three channels: hue = channel ratios (brightest channel scaled to full),
  // intensity = the brightest channel.
  const ch = $derived([outputs.brightness_r ?? 0, outputs.brightness_g ?? 0, outputs.brightness_b ?? 0]);
  const level = $derived(Math.max(...ch));
  const lit = $derived(level > 0.05);
  const mix = $derived(lit ? `rgb(${ch.map((v) => Math.round(255 * Math.min(1, v / level))).join(',')})` : '#e4e3dc');

  // 5 mm LED seen from above: flange with a flat on the cathode side (right, the common pin is the
  // second leg), dome inside it, and a thin plate behind the four legs. The plate spans the whole
  // footprint width so art, hit box and footprint stay one box.
  const FLAT = 0.25;
  const R = $derived(body.h / 2);
  const rim = $derived.by(() => {
    const x = body.cx + R - FLAT;
    const y = Math.sqrt(R * R - (R - FLAT) ** 2);
    return `M${x} ${-y} A${R} ${R} 0 1 0 ${x} ${y} Z`;
  });
  const domeR = $derived(R - 0.5);
  const LEG = ['#e5484d', '#f2f2f2', '#3dc47e', '#4a86ee'];
  const plate = $derived({ x: body.cx - body.w / 2, w: body.w });
</script>

{#if layer === 'halo'}
  {#if lit}
    <defs>
      <radialGradient id="part-glow-{id}">
        <stop offset="0" stop-color={mix} stop-opacity="0.65" />
        <stop offset="0.35" stop-color={mix} stop-opacity="0.35" />
        <stop offset="0.7" stop-color={mix} stop-opacity="0.1" />
        <stop offset="1" stop-color={mix} stop-opacity="0" />
      </radialGradient>
    </defs>
    <circle cx={body.cx} cy="0" r="7" fill="url(#part-glow-{id})" opacity={level} />
  {/if}
{:else}
  <rect x={plate.x} y="-0.75" width={plate.w} height="1.5" rx="0.75" fill="#2b2d33" stroke="#00000055" stroke-width="0.14" />
  <path d={rim} fill={lit ? mix : '#dedcd3'} opacity={lit ? 0.62 : 0.8} stroke="#00000044" stroke-width="0.18" />
  <circle cx={body.cx} cy="0" r={domeR} fill={mix} opacity={lit ? 0.86 + 0.14 * level : 0.7} stroke="#00000033" stroke-width="0.14" data-testid="rgb-dome" data-mix={mix} />
  <!-- three dies, one per colour, visible through the dome -->
  <circle cx={body.cx - 0.7} cy="0.45" r="0.32" fill="#d6504a" opacity={lit ? 0.18 : 0.6} />
  <circle cx={body.cx + 0.7} cy="0.45" r="0.32" fill="#4cae6a" opacity={lit ? 0.18 : 0.6} />
  <circle cx={body.cx} cy="-0.55" r="0.32" fill="#4a73d6" opacity={lit ? 0.18 : 0.6} />
  <circle cx={body.cx - 0.1} cy="0" r="1.55" fill="#ffffff" opacity={0.15 + 0.4 * level} />
  <ellipse cx={body.cx - 0.85} cy="-1.0" rx="0.85" ry="0.45" fill="#ffffff" opacity="0.6" transform={`rotate(-30 ${body.cx - 0.85} -1)`} />
  <!-- colour code on the legs: R, common (white), G, B -->
  {#each pins as p, i}
    <circle cx={p.x} cy="0" r="0.98" fill="none" stroke={LEG[i]} stroke-width="0.3" opacity="0.95" />
  {/each}
{/if}

