<script module lang="ts">
  import { ChartNoAxesColumn } from '@lucide/svelte';
  import type { PartMeta } from './types';
  export const part: PartMeta = { icon: ChartNoAxesColumn, halo: true };
</script>

<script lang="ts">
  import { PART_FILL } from '../components/canvas/artStyle';
  import type { ArtProps } from './types';
  let { def, body, pins, props, outputs, id, layer }: ArtProps = $props();

  const COLORS: Record<string, string> = { red: PART_FILL.led_red, green: PART_FILL.led_green, yellow: PART_FILL.led_yellow, blue: '#3d7bf0', white: '#f4f4ee' };
  const color = $derived(COLORS[props.color ?? (def.behavior.color as string) ?? 'green'] ?? PART_FILL.led_green);
  const N = 10;
  // Segment n sits between anode a(n) (top row) and cathode k(n) (bottom row), one per column.
  const level = $derived(Array.from({ length: N }, (_, i) => outputs[`brightness_${i + 1}`] ?? 0));
  const SEG_W = 1.9;
  const x0 = $derived(body.cx - body.w / 2);
  const y0 = $derived(body.cy - body.h / 2);
  const segH = $derived(body.h - 4.2);
</script>

{#if layer === 'halo'}
  {#each level as v, i}
    {#if v > 0.05}
      <defs>
        <radialGradient id="part-glow-{id}-{i}">
          <stop offset="0" stop-color={color} stop-opacity="0.6" />
          <stop offset="0.5" stop-color={color} stop-opacity="0.22" />
          <stop offset="1" stop-color={color} stop-opacity="0" />
        </radialGradient>
      </defs>
      <ellipse cx={pins[i].x} cy={body.cy} rx="3.1" ry={segH / 2 + 2.1} fill="url(#part-glow-{id}-{i})" opacity={v} />
    {/if}
  {/each}
{:else}
  <!-- black DIP housing with a notched, chamfered pin-1 corner -->
  <rect x={x0} y={y0} width={body.w} height={body.h} rx="0.7" fill="#1b1c21" stroke="#000000aa" stroke-width="0.16" />
  <rect x={x0 + 0.25} y={y0 + 0.25} width={body.w - 0.5} height={body.h - 0.5} rx="0.5" fill="none" stroke="#ffffff" stroke-opacity="0.07" stroke-width="0.12" />
  <path d={`M${x0} ${y0 + 2} L${x0 + 2} ${y0} L${x0} ${y0} Z`} fill="#0b0b0e" />
  {#each level as v, i}
    {@const sx = pins[i].x - SEG_W / 2}
    {@const sy = body.cy - segH / 2}
    <g data-testid="bar-seg" data-seg={i + 1} data-level={v.toFixed(2)}>
      <rect x={sx} y={sy} width={SEG_W} height={segH} rx="0.3" fill={color} opacity={0.14} />
      <rect x={sx} y={sy} width={SEG_W} height={segH} rx="0.3" fill={color} opacity={Math.min(1, v * 1.15)} stroke="#00000055" stroke-width="0.1" />
      {#if v > 0.05}
        <rect x={sx + 0.3} y={sy + 0.3} width={SEG_W - 0.6} height={segH - 0.6} rx="0.2" fill="#ffffff" opacity={0.28 * v} />
      {/if}
      <rect x={sx} y={sy} width={SEG_W} height={segH} rx="0.3" fill="none" stroke={color} stroke-opacity="0.55" stroke-width="0.1" />
    </g>
  {/each}
{/if}
