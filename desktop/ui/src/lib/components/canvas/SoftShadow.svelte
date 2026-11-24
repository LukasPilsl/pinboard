<script lang="ts">
  // Filter-free soft shadow: N stacked, very faint, round-joined strokes whose reach follows a
  // quadratic tail, so the opacity falloff is smooth (no visible band edges) and nothing is
  // re-rasterised per pan frame like an feDropShadow would be.
  let { points, rect, rx = 0, spread = 3, dy = 1, opacity = 0.3 }: { points?: string; rect?: { x: number; y: number; w: number; h: number }; rx?: number; spread?: number; dy?: number; opacity?: number } = $props();
  const N = 40;
  const layers = $derived(Array.from({ length: N }, (_, i) => 2 * spread * (1 - Math.sqrt(1 - (i + 1) / N))));
</script>

<g transform="translate(0 {dy})" fill="#0b1220" stroke="#0b1220" stroke-linejoin="round" fill-opacity={opacity / N} stroke-opacity={opacity / N} pointer-events="none">
  {#each layers as w}
    {#if rect}
      <rect x={rect.x} y={rect.y} width={rect.w} height={rect.h} {rx} stroke-width={w} />
    {:else}
      <polygon {points} stroke-width={w} />
    {/if}
  {/each}
</g>
