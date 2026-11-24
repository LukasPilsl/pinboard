<script lang="ts">
  // Renders art.json as flat vector shapes in world mm. Everything here is plain SVG, so it stays crisp at any zoom.
  import type { BoardData, Shape } from '../../board';
  import { PALETTES, PART_FILL, R_BODY, R_SMD, SILK, arcPath, bodyFill, keepLabel, labelSize, labelText, resolveLabel, type Box } from './artStyle';
  import type { Pin } from './pins';
  import Led from './Led.svelte';

  interface Props {
    data: BoardData;
    pins: Pin[];
    k: number; // screen px per mm, only used to hide text that would be unreadably small
    leds?: Record<string, boolean>;
    hover?: Pin | null;
  }
  let { data, pins, k, leds = { ON: true }, hover = null }: Props = $props();

  const art = $derived(data.art);
  const pal = $derived(PALETTES[data.id] ?? PALETTES.uno);
  const outline = $derived(art.layers.flatMap((l) => l.shapes).find((s) => s.t === 'polygon') as Shape);
  const outlinePts = $derived((outline.points as number[][]).map((p) => p.join(',')).join(' '));
  const holes = $derived(
    art.layers[0].shapes.filter((s) => s.t === 'circle' && s.color === 'pad_gold') as Shape[],
  );
  const headers = $derived(art.components.filter((c) => c.kind === 'header'));
  const parts = $derived(art.components.filter((c) => c.kind !== 'led'));
  const ledParts = $derived(art.components.filter((c) => c.kind === 'led'));
  const silk = $derived(art.layers.filter((l) => l.kind === 'silkscreen').flatMap((l) => l.shapes));
  const pads = $derived(
    art.layers
      .filter((l) => l.kind === 'copper')
      .flatMap((l) => l.shapes)
      .filter((s) => s.t === 'circle' && s.color === 'pad_gold'),
  );
  const inHeader = (x: number, y: number) =>
    headers.some((h) => x >= h.bbox[0] - 0.2 && x <= h.bbox[2] + 0.2 && y >= h.bbox[1] - 0.2 && y <= h.bbox[3] + 0.2);
  const nearLed = (x: number, y: number) =>
    ledParts.some((c) => x > c.bbox[0] - 6 && x < c.bbox[2] + 6 && y > c.bbox[1] - 6 && y < c.bbox[3] + 6);
  /** Eagle writes upside-down (180 deg) text as right-reading text that ends at x. Labels are placed in order,
   * each kept clear of mounting holes and of labels already placed. */
  const labels = $derived.by(() => {
    const placed: Box[] = [];
    return art.labels
      .filter((l) => keepLabel(l.text) && (l.text === 'ON' || !nearLed(l.x_mm, l.y_mm)))
      .map((l) => {
        const rot = l.rotation_deg === 180 ? 0 : l.rotation_deg;
        const { label, box } = resolveLabel(
          { text: labelText(l.text), x: l.x_mm, y: l.y_mm, size: labelSize(l.size_mm), rot, end: l.rotation_deg === 180 },
          holes.map((h) => ({ x: h.x as number, y: h.y as number, r: h.r as number })),
          placed,
        );
        placed.push(box);
        return { ...label, px: label.size * k };
      });
  });
</script>

<defs>
  <linearGradient id="pcb-{data.id}" x1="0" y1="0" x2="0" y2="1">
    <stop offset="0" stop-color={pal.top} />
    <stop offset="1" stop-color={pal.bottom} />
  </linearGradient>
  <linearGradient id="metal" x1="0" y1="0" x2="0" y2="1">
    <stop offset="0" stop-color="#f4f6f9" />
    <stop offset="0.5" stop-color="#d3d8e0" />
    <stop offset="1" stop-color="#a9b0bc" />
  </linearGradient>
  <linearGradient id="plastic-{data.id}" x1="0" y1="0" x2="0" y2="1">
    <stop offset="0" stop-color="#2d333c" />
    <stop offset="1" stop-color="#15181e" />
  </linearGradient>
  <linearGradient id="ic-{data.id}" x1="0" y1="0" x2="0" y2="1">
    <stop offset="0" stop-color="#3b424d" />
    <stop offset="1" stop-color="#1b1f26" />
  </linearGradient>
  <linearGradient id="smd-{data.id}" x1="0" y1="0" x2="0" y2="1">
    <stop offset="0" stop-color="#d9ceb6" />
    <stop offset="1" stop-color="#b9ac90" />
  </linearGradient>
  <linearGradient id="gold-{data.id}" x1="0" y1="0" x2="0" y2="1">
    <stop offset="0" stop-color="#f3d77a" />
    <stop offset="1" stop-color="#c79a2e" />
  </linearGradient>
  <linearGradient id="bevel-{data.id}" x1="0" y1="0" x2="0" y2="1">
    <stop offset="0" stop-color="#ffffff" stop-opacity="0.22" />
    <stop offset="0.12" stop-color="#ffffff" stop-opacity="0" />
    <stop offset="0.88" stop-color="#000000" stop-opacity="0" />
    <stop offset="1" stop-color="#000000" stop-opacity="0.25" />
  </linearGradient>
  <filter id="board-shadow" x="-10%" y="-10%" width="120%" height="125%">
    <feDropShadow dx="0" dy="1.6" stdDeviation="2.2" flood-color="#0b1220" flood-opacity="0.28" />
    <feDropShadow dx="0" dy="0.3" stdDeviation="0.4" flood-color="#0b1220" flood-opacity="0.35" />
  </filter>
  <filter id="glow" x="-100%" y="-100%" width="300%" height="300%">
    <feGaussianBlur stdDeviation="1.4" />
  </filter>
</defs>

<g data-testid="board-art" data-board={data.id}>
  <polygon
    points={outlinePts}
    fill="url(#pcb-{data.id})"
    stroke={pal.edge}
    stroke-width="0.35"
    stroke-linejoin="round"
    filter="url(#board-shadow)"
  />
  <polygon points={outlinePts} fill="url(#bevel-{data.id})" stroke="#ffffff" stroke-opacity="0.14" stroke-width="0.3" stroke-linejoin="round" pointer-events="none" />

  <!-- mounting holes -->
  {#each holes as h}
    <circle cx={h.x} cy={h.y} r={h.r} fill="#e4e7ec" opacity="0.92" />
    <circle cx={h.x} cy={h.y} r={h.r - 0.7} fill="var(--canvas)" stroke="#00000040" stroke-width="0.2" />
  {/each}

  <!-- parts (everything except the on-board LEDs): shared radii, shared gradients -->
  {#each parts as c}
    {#each c.shapes as s}
      {#if s.t === 'rounded_rect'}
        {@const w = s.x1 - s.x0}
        {@const h = s.y1 - s.y0}
        {@const small = s.color === 'capacitor_tan' || s.color === 'resistor_body'}
        <rect
          x={s.x0}
          y={s.y0}
          width={w}
          height={h}
          rx={Math.min(small ? R_SMD : R_BODY, w / 2, h / 2)}
          fill={bodyFill(c.kind, s.color, data.id)}
          stroke="#000000"
          stroke-opacity="0.28"
          stroke-width="0.15"
        />
        {#if s.color === 'chip_black' && c.kind !== 'header' && c.kind !== 'dc_jack' && Math.min(w, h) > 3}
          <circle cx={s.x0 + 1.1} cy={s.y0 + 1.1} r="0.38" fill="#ffffff" opacity="0.35" />
        {/if}
      {/if}
    {/each}
  {/each}

  <!-- header pads become sockets with a gold pin; other pads are plain gold rings -->
  {#each pads as p}
    {#if inHeader(p.x, p.y)}
      <rect x={p.x - 0.8} y={p.y - 0.8} width="1.6" height="1.6" rx="0.3" fill="#07090c" />
      <rect x={p.x - 0.34} y={p.y - 0.34} width="0.68" height="0.68" rx="0.12" fill="url(#gold-{data.id})" />
    {:else}
      <circle cx={p.x} cy={p.y} r={p.r * 0.75} fill="url(#gold-{data.id})" />
      <circle cx={p.x} cy={p.y} r={p.r * 0.38} fill="#0a2a33" />
    {/if}
  {/each}

  <!-- silkscreen: one stroke weight for everything -->
  <g stroke={SILK.color} stroke-opacity={SILK.opacity} stroke-width={SILK.stroke} stroke-linecap="round" stroke-linejoin="round" fill="none">
    {#each silk as s}
      {#if s.t === 'line'}
        <line x1={s.x0} y1={s.y0} x2={s.x1} y2={s.y1} />
      {:else if s.t === 'arc'}
        <path d={arcPath(s.x, s.y, s.r, s.start_deg, s.sweep_deg)} />
      {/if}
    {/each}
  </g>

  {#each ledParts as c}
    <Led name={c.name} bbox={c.bbox} color={PART_FILL[c.shapes[0].color ?? ''] ?? '#fff'} lit={!!leds[c.name]} />
  {/each}

  <!-- section and identity labels; per-pin names live in the hover tooltip -->
  <g class="silk" fill={SILK.color} fill-opacity={SILK.opacity}>
    {#each labels as l}
      {#if l.px >= 4.5}
        <text
          x={l.x}
          y={l.y}
          font-size={l.size}
          text-anchor={l.end ? 'end' : 'start'}
          transform={l.rot ? `rotate(${-l.rot} ${l.x} ${l.y})` : undefined}>{l.text}</text
        >
      {/if}
    {/each}
  </g>

  <!-- pin hit targets -->
  <g class="pins">
    {#each pins as p}
      <circle class="pin" class:hot={hover?.name === p.name && hover?.header === p.header} cx={p.x} cy={p.y} r="1.2" data-testid={`pin-${p.name}-${p.header}`} data-pin={p.name} />
    {/each}
  </g>
</g>

<style>
  .silk text {
    font-family: var(--font);
    font-weight: 600;
    letter-spacing: 0.02em;
    text-rendering: geometricPrecision;
    pointer-events: none;
    user-select: none;
  }
  .pin {
    fill: transparent;
    stroke: none;
  }
  .pin.hot {
    fill: color-mix(in srgb, var(--accent) 30%, transparent);
    stroke: var(--accent);
    stroke-width: 0.28;
  }
</style>
