<script module lang="ts">
  import { Cpu } from '@lucide/svelte';
  import type { PartMeta } from './types';
  export const part: PartMeta = { icon: Cpu };
</script>

<script lang="ts">
  import { PART_FILL } from '../components/canvas/artStyle';
  import type { ArtProps } from './types';
  let { pins, body, outputs }: ArtProps = $props();
  const bx0 = $derived(body.cx - body.w / 2);
  const by0 = $derived(body.cy - body.h / 2);
  const yTop = $derived(pins[0].y);
  const yBot = $derived(pins[8].y);
  const x0 = $derived(bx0 + 0.9);
  const w = $derived(body.w - 1.8);
  const high = (name: string) => (outputs[name] ?? 0) >= 0.5;
</script>

<!-- invisible frame: art bounds equal the footprint box -->
<rect x={bx0} y={by0} width={body.w} height={body.h} fill="none" />
<!-- DIP-16 package between the two pin rows -->
<rect x={x0} y={yTop + 1.1} width={w} height={yBot - yTop - 2.2} rx="0.5" fill={PART_FILL.chip_black} stroke="#00000099" stroke-width="0.15" />
<path d={`M ${x0} ${body.cy - 0.9} A 0.9 0.9 0 0 0 ${x0} ${body.cy + 0.9}`} fill="none" stroke="#ffffff" stroke-opacity="0.3" stroke-width="0.2" />
<circle cx={x0 + 1.2} cy={yBot - 2.0} r="0.35" fill="#ffffff" opacity="0.45" />
<text x={body.cx + 0.4} y={body.cy + 0.75} font-size="2" text-anchor="middle" fill="#e6e9ee" font-weight="600" data-testid="hc595-label">74HC595</text>
<!-- leg stubs and output state markers -->
{#each pins as p, i}
  <rect x={p.x - 0.45} y={p.y < body.cy ? p.y : yBot - 1.1} width="0.9" height="1.1" fill="#cfd4dc" />
  {#if /^q\d$/.test(p.name) && high(p.name)}
    <circle cx={p.x} cy={p.y < body.cy ? p.y + 2.1 : p.y - 2.1} r="0.55" fill="#37d27a" data-testid={`hc595-${p.name}`} data-on="true" />
  {/if}
{/each}
