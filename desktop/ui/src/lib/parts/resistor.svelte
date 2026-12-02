<script module lang="ts">
  import { Zap } from '@lucide/svelte';
  import type { PartMeta } from './types';
  export const part: PartMeta = { icon: Zap };
</script>

<script lang="ts">
  import { resistorBands } from '../circuit/geometry';
  import type { ArtProps } from './types';
  let { def, pins, body, props }: ArtProps = $props();
  const bx0 = $derived(body.cx - body.w / 2);
  const by0 = $derived(body.cy - body.h / 2);
  const ohms = $derived(props.resistance_ohm ?? (def.behavior.resistance_ohm as number) ?? 220);
  const bands = $derived(resistorBands(ohms));
  const BAND: Record<string, string> = {
    black: '#1c1d22', brown: '#7a4a21', red: '#d63a2f', orange: '#f08a24', yellow: '#f2c230', green: '#2e9e5b',
    blue: '#3a6fd8', violet: '#8a4fc7', grey: '#8d93a0', white: '#f4f4f4', gold: '#d2a93a', silver: '#c8ccd3',
  };
</script>

<!-- leads run to the footprint ends; the body sits between the leg dots -->
<line x1={bx0} y1="0" x2={bx0 + body.w} y2="0" stroke="#b9bfca" stroke-width="0.5" />
<rect x={pins[0].x + 2.3} y={by0} width={pins[1].x - pins[0].x - 4.6} height={body.h} rx="1" fill="#e0cfae" stroke="#00000033" stroke-width="0.15" />
<rect x={pins[0].x + 2.3} y={by0 + 0.2} width={pins[1].x - pins[0].x - 4.6} height="0.7" rx="0.35" fill="#ffffff" opacity="0.28" />
{#if bands}
  {#each [0, 1, 2] as i}
    <rect x={pins[0].x + 3.5 + i * 0.95} y={by0} width="0.5" height={body.h} fill={BAND[bands[i]]} />
  {/each}
  <rect x={pins[1].x - 3.5 - 0.4} y={by0} width="0.5" height={body.h} fill={BAND.gold} />
{/if}
