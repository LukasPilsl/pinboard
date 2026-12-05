<script module lang="ts">
  import { Zap } from '@lucide/svelte';
  import type { PartMeta } from './types';
  // TO-92 front view above the pin row; the hit box reaches up 4.8 mm above the pins and 2.2 mm below them (height 7), room for the pin letters.
  export const part: PartMeta = { icon: Zap, body: { anchor: 'below', margin: 4.8 } };
</script>

<script lang="ts">
  import { PKG, pinLetters, to92 } from './to-package';
  import type { ArtProps } from './types';
  let { def, pins, body }: ArtProps = $props();
  const g = $derived(to92(pins));
  const pl = $derived(pinLetters(pins));
  const bx0 = $derived(body.cx - body.w / 2);
  const by0 = $derived(body.cy - body.h / 2);
  // Printed marking: the type number, as on the real package (component name "npn-2n2222" -> 2N2222).
  const label = $derived(def.name.replace(/^(npn|pnp)-/, '').toUpperCase());
  const polarity = $derived((def.behavior as any)?.polarity === 'pnp' ? 'PNP' : 'NPN');
</script>

<rect x={bx0} y={by0} width={body.w} height={body.h} fill="none" pointer-events="none" />
<g data-testid="bjt-art" data-polarity={polarity}>
  {#each g.legs as l}
    <line x1={l.x} y1={l.y0} x2={l.x} y2={l.y1} stroke={PKG.steel} stroke-width="0.5" stroke-linecap="round" />
  {/each}
  <path d={g.body} fill={PKG.plastic} stroke={PKG.rim} stroke-width="0.18" stroke-linejoin="round" />
  <path d={g.shine} fill="none" stroke="#ffffff" stroke-opacity="0.16" stroke-width="0.35" stroke-linecap="round" />
  <rect x={g.cx - g.r + 0.15} y={g.flatY - 0.5} width={2 * g.r - 0.3} height="0.35" fill="#000000" opacity="0.35" />
  <text x={g.cx} y={g.labelY - 0.1} font-size="0.98" font-weight="700" text-anchor="middle" fill={PKG.print} font-family="system-ui, sans-serif">{label}</text>
  <text x={g.cx} y={g.labelY - 1.45} font-size="0.75" font-weight="600" text-anchor="middle" fill={PKG.printDim} font-family="system-ui, sans-serif">{polarity}</text>
  <g data-testid="pin-letters" font-family="system-ui, sans-serif" font-size={pl.size} font-weight="700" text-anchor="middle" fill={PKG.print} stroke="#000000" stroke-opacity="0.75" stroke-width="0.22" paint-order="stroke">
    <title>{pl.title}</title>
    {#each pl.letters as l}
      <text x={l.x} y={pl.y}>{l.ch}<title>{l.name}</title></text>
    {/each}
  </g>
</g>
