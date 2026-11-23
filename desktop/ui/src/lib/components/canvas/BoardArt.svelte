<script lang="ts">
  // Renders art.json as flat vector shapes in world mm. Everything here is plain SVG, so it stays crisp at any zoom.
  import type { BoardData, Shape } from '../../board';
  import { PALETTES, PART_FILL, arcPath, keepLabel, labelText } from './artStyle';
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
  /** Eagle writes upside-down (180 deg) text as right-reading text that ends at x. */
  function place(l: (typeof art.labels)[number]) {
    const size = l.size_mm * 0.92;
    const rot = l.rotation_deg === 180 ? 0 : l.rotation_deg;
    const len = labelText(l.text).length * size * 0.62;
    let x = l.x_mm;
    let end = l.rotation_deg === 180;
    if (rot === 0) {
      // keep section labels off the mounting holes: slide left until clear
      for (let i = 0; i < 40; i++) {
        const x0 = end ? x - len : x;
        const hit = holes.some(
          (h) => Math.abs(h.y - l.y_mm + size / 3) < h.r + size / 2 && x0 < h.x + h.r + 0.6 && x0 + len > h.x - h.r - 0.6,
        );
        if (!hit) break;
        x -= 0.5;
      }
    }
    return { text: labelText(l.text), x, y: l.y_mm, size, rot, end, px: l.size_mm * k };
  }
  const labels = $derived(art.labels.filter((l) => keepLabel(l.text) && (l.text === 'ON' || !nearLed(l.x_mm, l.y_mm))).map(place));
</script>

<defs>
  <linearGradient id="pcb-{data.id}" x1="0" y1="0" x2="0" y2="1">
    <stop offset="0" stop-color={pal.top} />
    <stop offset="1" stop-color={pal.bottom} />
  </linearGradient>
  <linearGradient id="metal" x1="0" y1="0" x2="0" y2="1">
    <stop offset="0" stop-color="#eef0f4" />
    <stop offset="1" stop-color="#b8bec9" />
  </linearGradient>
  <filter id="board-shadow" x="-10%" y="-10%" width="120%" height="125%">
    <feDropShadow dx="0" dy="1.6" stdDeviation="2.2" flood-color="#0b1220" flood-opacity="0.28" />
    <feDropShadow dx="0" dy="0.3" stdDeviation="0.4" flood-color="#0b1220" flood-opacity="0.35" />
  </filter>
  <filter id="glow" x="-100%" y="-100%" width="300%" height="300%">
    <feGaussianBlur stdDeviation="0.9" />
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
  <!-- subtle inner highlight along the edge -->
  <polygon points={outlinePts} fill="none" stroke="#ffffff" stroke-opacity="0.16" stroke-width="0.5" stroke-linejoin="round" transform="translate(0 0.25)" clip-path="none" style="mix-blend-mode: screen" />

  <!-- mounting holes -->
  {#each holes as h}
    <circle cx={h.x} cy={h.y} r={h.r} fill="#e4e7ec" opacity="0.92" />
    <circle cx={h.x} cy={h.y} r={h.r - 0.7} fill="var(--canvas)" stroke="#00000040" stroke-width="0.2" />
  {/each}

  <!-- parts (everything except the on-board LEDs) -->
  {#each parts as c}
    {#each c.shapes as s}
      {#if s.t === 'rounded_rect'}
        <rect
          x={s.x0}
          y={s.y0}
          width={s.x1 - s.x0}
          height={s.y1 - s.y0}
          rx={Math.min(Math.max(s.radius, 0.25), (s.x1 - s.x0) / 2, (s.y1 - s.y0) / 2)}
          fill={s.color === 'metal' ? 'url(#metal)' : (PART_FILL[s.color ?? ''] ?? '#888')}
          stroke="#00000030"
          stroke-width="0.15"
        />
      {/if}
    {/each}
  {/each}

  <!-- header pads become sockets with a gold pin; other pads are plain gold rings -->
  {#each pads as p}
    {#if inHeader(p.x, p.y)}
      <rect x={p.x - 0.8} y={p.y - 0.8} width="1.6" height="1.6" rx="0.3" fill="#07090c" />
      <rect x={p.x - 0.32} y={p.y - 0.32} width="0.64" height="0.64" rx="0.1" fill="#e2bf5b" />
    {:else}
      <circle cx={p.x} cy={p.y} r={p.r * 0.75} fill="#d9b44a" />
      <circle cx={p.x} cy={p.y} r={p.r * 0.38} fill="#0a2a33" />
    {/if}
  {/each}

  <!-- silkscreen: one stroke weight for everything -->
  <g stroke="#f4f7f8" stroke-opacity="0.78" stroke-width="0.26" stroke-linecap="round" stroke-linejoin="round" fill="none">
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
  <g class="silk" fill="#f4f7f8" fill-opacity="0.9">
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
    font-weight: 650;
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
