<script module lang="ts">
  import { Power } from '@lucide/svelte';
  import type { PartMeta } from './types';
  // TO-92 front view above the pin row; the hit box reaches up 4.8 mm above the pins and 2.2 mm below them (height 7), room for the pin letters.
  export const part: PartMeta = { icon: Power, body: { anchor: 'below', margin: 4.8 } };
</script>

<script lang="ts">
  import { PKG, pinLetters, to92 } from './to-package';
  import type { ArtProps } from './types';
  let { pins, body }: ArtProps = $props();
  const s = $derived(to92(pins));
  const pl = $derived(pinLetters(pins));
  const bx0 = $derived(body.cx - body.w / 2);
  const by0 = $derived(body.cy - body.h / 2);
</script>

<rect x={bx0} y={by0} width={body.w} height={body.h} fill="none" pointer-events="none" />
<g data-testid="mosfet-art" data-package="TO-92" data-polarity="N-MOSFET">
  {#each s.legs as l}
    <line x1={l.x} y1={l.y0} x2={l.x} y2={l.y1} stroke={PKG.steel} stroke-width="0.5" stroke-linecap="round" />
  {/each}
  <path d={s.body} fill={PKG.plastic} stroke={PKG.rim} stroke-width="0.18" stroke-linejoin="round" />
  <path d={s.shine} fill="none" stroke="#ffffff" stroke-opacity="0.16" stroke-width="0.35" stroke-linecap="round" />
  <rect x={s.cx - s.r + 0.15} y={s.flatY - 0.5} width={2 * s.r - 0.3} height="0.35" fill="#000000" opacity="0.35" />
  <text x={s.cx} y={s.labelY - 0.1} font-size="0.98" font-weight="700" text-anchor="middle" fill={PKG.print} font-family="system-ui, sans-serif">2N7000</text>
  <text x={s.cx} y={s.labelY - 1.45} font-size="0.75" font-weight="600" text-anchor="middle" fill={PKG.printDim} font-family="system-ui, sans-serif">N-MOS</text>
  <g data-testid="pin-letters" font-family="system-ui, sans-serif" font-size={pl.size} font-weight="700" text-anchor="middle" fill={PKG.print} stroke="#000000" stroke-opacity="0.75" stroke-width="0.22" paint-order="stroke">
    <title>{pl.title}</title>
    {#each pl.letters as l}
      <text x={l.x} y={pl.y}>{l.ch}<title>{l.name}</title></text>
    {/each}
  </g>
</g>
