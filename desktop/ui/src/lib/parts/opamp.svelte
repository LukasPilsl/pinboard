<script module lang="ts">
  import { Triangle } from '@lucide/svelte';
  import type { PartMeta } from './types';
  // DIP-8: pins in two rows 7.62 mm apart, so it straddles the centre channel of the breadboard.
  export const part: PartMeta = { icon: Triangle };
</script>

<script lang="ts">
  import { PKG } from './to-package';
  import type { ArtProps } from './types';
  let { pins, body }: ArtProps = $props();
  const bx0 = $derived(body.cx - body.w / 2);
  const by0 = $derived(body.cy - body.h / 2);
  // Plastic body between the rows: 9.4 x 6.35 mm, the legs bridge the gap to the pins.
  const x0 = $derived(body.cx - 4.7);
  const y0 = $derived(body.cy - 3.175);
  const W = 9.4;
  const H = 6.35;
</script>

<rect x={bx0} y={by0} width={body.w} height={body.h} fill="none" pointer-events="none" />
<g data-testid="opamp-art">
  <!-- legs: a short flat strip from the body edge to each pin -->
  {#each pins as p}
    {@const top = p.y < body.cy}
    <rect x={p.x - 0.4} y={top ? p.y : y0 + H - 0.1} width="0.8" height={top ? y0 - p.y + 0.1 : p.y - (y0 + H) + 0.1} fill={PKG.steel} stroke="#00000044" stroke-width="0.08" />
  {/each}
  <rect x={x0} y={y0} width={W} height={H} rx="0.5" fill={PKG.plastic} stroke={PKG.rim} stroke-width="0.18" />
  <rect x={x0 + 0.4} y={y0 + 0.3} width={W - 0.8} height="0.45" rx="0.22" fill="#ffffff" opacity="0.1" />
  <!-- notch on the left end and pin 1 dot -->
  <path d={`M ${x0} ${body.cy - 0.95} A 0.95 0.95 0 0 1 ${x0} ${body.cy + 0.95} Z`} fill="#0b0c0f" stroke={PKG.rim} stroke-width="0.12" />
  <circle cx={x0 + 0.95} cy={y0 + 0.95} r="0.38" fill="#0b0c0f" stroke="#ffffff" stroke-opacity="0.25" stroke-width="0.1" />
  <text x={body.cx + 0.4} y={body.cy - 0.1} font-size="1.8" font-weight="700" text-anchor="middle" fill={PKG.print} font-family="system-ui, sans-serif" letter-spacing="0.1">LM358</text>
  <text x={body.cx + 0.4} y={body.cy + 1.35} font-size="0.8" font-weight="600" text-anchor="middle" fill={PKG.printDim} font-family="system-ui, sans-serif" letter-spacing="0.05">DUAL OP-AMP</text>
</g>
