<script module lang="ts">
  import { Lightbulb } from '@lucide/svelte';
  import type { PartMeta } from './types';
  export const part: PartMeta = { icon: Lightbulb, halo: true };
</script>

<script lang="ts">
  import { PART_FILL } from '../components/canvas/artStyle';
  import type { ArtProps } from './types';
  let { def, pins, body, props, outputs, id, layer }: ArtProps = $props();
  const level = $derived(outputs.brightness ?? 0);
  const lit = $derived(level > 0.05);
  const COLORS: Record<string, string> = { red: PART_FILL.led_red, green: PART_FILL.led_green, yellow: PART_FILL.led_yellow, blue: '#3d7bf0', white: '#f4f4ee' };
  const color = $derived(COLORS[props.color ?? (def.behavior.color as string) ?? 'red'] ?? PART_FILL.led_red);

  // 5 mm LED seen from above: a base rim (the flange) with a small flat on the cathode side (right
  // in the local frame), and the round dome sitting inside it. The flat trims the rim by FLAT mm,
  // which stays inside the 1 px art-bounds tolerance of the hit box invariant.
  const FLAT = 0.25;
  const R = $derived(body.w / 2);
  const rim = $derived.by(() => {
    const x = body.cx + R - FLAT;
    const y = Math.sqrt(R * R - (R - FLAT) ** 2);
    return `M${x} ${-y} A${R} ${R} 0 1 0 ${x} ${y} Z`;
  });
  const domeR = $derived(R - 0.5);
</script>

{#if layer === 'halo'}
  {#if lit}
    <defs>
      <radialGradient id="part-glow-{id}">
        <stop offset="0" stop-color={color} stop-opacity="0.65" />
        <stop offset="0.35" stop-color={color} stop-opacity="0.35" />
        <stop offset="0.7" stop-color={color} stop-opacity="0.1" />
        <stop offset="1" stop-color={color} stop-opacity="0" />
      </radialGradient>
    </defs>
    <circle cx={body.cx} cy="0" r="6.2" fill="url(#part-glow-{id})" opacity={level} />
  {/if}
{:else}
  <path d={rim} fill={color} opacity="0.62" stroke="#00000044" stroke-width="0.18" />
  <circle cx={body.cx} cy="0" r={domeR} fill={color} opacity={0.86 + 0.14 * level} stroke="#00000033" stroke-width="0.14" />
  <circle cx={body.cx - 0.1} cy="0" r="1.55" fill="#ffffff" opacity={0.2 + 0.35 * level} />
  <ellipse cx={body.cx - 0.85} cy="-1.0" rx="0.85" ry="0.45" fill="#ffffff" opacity="0.6" transform={`rotate(-30 ${body.cx - 0.85} -1)`} />
  <!-- polarity: anode (+) mark; the flat rim marks the cathode -->
  <text x={pins[0].x - 0.1} y="-1.45" font-size="1.1" text-anchor="middle" class="plus">+</text>
{/if}

<style>
  .plus {
    font-family: var(--font);
    font-weight: 800;
    fill: #ffffff;
    opacity: 0.9;
    pointer-events: none;
  }
</style>
