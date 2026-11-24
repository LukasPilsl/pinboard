<script lang="ts">
  // One on-board LED (L, TX, RX, ON). `lit` is driven by the simulation later.
  let { name, bbox, color, lit = false }: { name: string; bbox: number[]; color: string; lit?: boolean } = $props();
  const [x0, y0, x1, y1] = $derived(bbox as [number, number, number, number]);
  const w = $derived(x1 - x0);
  const h = $derived(y1 - y0);
</script>

<g class="led" class:lit data-led={name} data-testid={`led-${name}`} data-lit={lit}>
  {#if lit}
    <rect x={x0 - 3} y={y0 - 3} width={w + 6} height={h + 6} fill="url(#led-glow-{name})" />
    <defs>
      <radialGradient id="led-glow-{name}" gradientUnits="objectBoundingBox" cx="0.5" cy="0.5" r="0.5">
        <stop offset="0" stop-color={color} stop-opacity="0.7" />
        <stop offset="0.3" stop-color={color} stop-opacity="0.4" />
        <stop offset="0.6" stop-color={color} stop-opacity="0.12" />
        <stop offset="1" stop-color={color} stop-opacity="0" />
      </radialGradient>
    </defs>
  {/if}
  <rect x={x0} y={y0} width={w} height={h} rx="0.3" fill={color} opacity={lit ? 1 : 0.4} stroke="#00000033" stroke-width="0.12" />
  {#if lit}
    <rect x={x0 + w * 0.2} y={y0 + h * 0.2} width={w * 0.6} height={h * 0.3} rx="0.15" fill="#ffffff" opacity="0.7" />
  {/if}
</g>
