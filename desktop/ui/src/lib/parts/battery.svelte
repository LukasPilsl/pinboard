<script module lang="ts">
  import { BatteryFull } from '@lucide/svelte';
  import type { PartMeta } from './types';
  // One art module for every `battery` component (9 V block, AA packs, coin cell): the style follows
  // the component name. The body hangs just below the pin row so the leads and snaps sit at its top edge.
  export const part: PartMeta = { icon: BatteryFull, body: { anchor: 'below', margin: 1.5 } };
</script>

<script lang="ts">
  import type { ArtProps } from './types';
  let { def, pins, body, outputs }: ArtProps = $props();
  const kind = $derived(def.name.includes('9v') ? '9v' : def.name.includes('coin') ? 'coin' : 'aa');
  const bx0 = $derived(body.cx - body.w / 2);
  const by0 = $derived(body.cy - body.h / 2);
  const bx1 = $derived(bx0 + body.w);
  const by1 = $derived(by0 + body.h);
  const plus = $derived(pins.find((p) => p.name === 'plus') ?? pins[0]);
  const minus = $derived(pins.find((p) => p.name === 'minus') ?? pins[1]);
  const cells = $derived(Math.max(1, Math.round(Number((def.behavior as any)?.voltage_v ?? 3) / 1.5)));
  const label = $derived(`${Number((def.behavior as any)?.voltage_v ?? 3)} V`);
  const live = $derived(outputs.volts);
  // AA channels: stacked rows under the lead strip.
  const rows = $derived(Array.from({ length: cells }, (_, i) => i));
  const leadH = 4.2;
  const chH = $derived((body.h - leadH - 1.2) / cells);
  const C = { ink: '#e8ebf0', dark: '#1d1f24', cap: '#b4bbc6', capHi: '#dfe3ea', copper: '#c06a2a', black: '#24262c', holder: '#2b2e35', chan: '#3d424b' };
</script>

{#if kind === '9v'}
  <!-- 9 V block: dark body, crimped silver top, copper band, snap terminals at the pins -->
  <rect x={bx0} y={by0} width={body.w} height={body.h} rx="1.5" fill={C.black} stroke="#000000aa" stroke-width="0.16" />
  <rect x={bx0 + 0.4} y={by0 + 0.4} width={body.w - 0.8} height="4.2" rx="1.1" fill={C.cap} />
  <rect x={bx0 + 0.9} y={by0 + 0.8} width={body.w - 1.8} height="1" rx="0.5" fill={C.capHi} opacity="0.7" />
  <rect x={bx0} y={by0 + 6.4} width={body.w} height="5.6" fill={C.copper} />
  <rect x={bx0} y={by0 + 6.4} width={body.w} height="0.9" fill="#ffffff" opacity="0.22" />
  <text x={body.cx} y={by0 + 11} font-size="4.4" font-weight="800" text-anchor="middle" fill="#14161a" font-family="system-ui, sans-serif">9V</text>
  <text x={body.cx} y={by1 - 2.2} font-size="1.7" font-weight="600" text-anchor="middle" fill={C.cap} font-family="system-ui, sans-serif" letter-spacing="0.2">ALKALINE</text>
  <!-- plus: round female snap, minus: male stud -->
  <circle cx={plus.x} cy={plus.y} r="1.55" fill={C.capHi} stroke="#00000088" stroke-width="0.14" />
  <circle cx={plus.x} cy={plus.y} r="0.95" fill="#6b7280" />
  <circle cx={minus.x} cy={minus.y} r="1.3" fill={C.capHi} stroke="#00000088" stroke-width="0.14" />
  <text x={plus.x} y={plus.y + 4.0} font-size="2.2" font-weight="800" text-anchor="middle" fill="#14161a" font-family="system-ui, sans-serif">+</text>
  <text x={minus.x} y={minus.y + 4.0} font-size="2.2" font-weight="800" text-anchor="middle" fill="#14161a" font-family="system-ui, sans-serif">&#8722;</text>
{:else if kind === 'aa'}
  <!-- AA holder: black shell with one channel per cell, cells laid out in series -->
  <rect x={bx0} y={by0} width={body.w} height={body.h} rx="1.2" fill={C.holder} stroke="#000000aa" stroke-width="0.16" />
  <rect x={bx0 + 0.5} y={by0 + 0.5} width={body.w - 1} height="0.9" rx="0.4" fill="#ffffff" opacity="0.1" />
  {#each rows as i}
    {@const cy = by0 + leadH + 0.6 + chH * i + chH / 2}
    {@const nubLeft = i % 2 === 0}
    <rect x={bx0 + 1.2} y={cy - chH / 2 + 0.3} width={body.w - 2.4} height={chH - 0.6} rx="0.9" fill={C.chan} />
    <!-- cell: black body, copper top end carries the plus nub -->
    <rect x={bx0 + 2.6} y={cy - chH / 2 + 0.9} width={body.w - 5.2} height={chH - 1.8} rx="0.9" fill={C.black} stroke="#00000088" stroke-width="0.12" />
    <rect x={nubLeft ? bx0 + 2.6 : bx1 - 2.6 - 6} y={cy - chH / 2 + 0.9} width="6" height={chH - 1.8} rx="0.9" fill={C.copper} />
    <rect x={nubLeft ? bx0 + 1.8 : bx1 - 2.6} y={cy - 0.9} width="0.8" height="1.8" rx="0.3" fill={C.cap} />
    <text x={body.cx} y={cy + 0.7} font-size="2" font-weight="700" text-anchor="middle" fill={C.ink} font-family="system-ui, sans-serif" opacity="0.85">AA 1.5V</text>
  {/each}
  <!-- leads: red plus, black minus, into the first and last channel -->
  <path d={`M ${plus.x} ${plus.y} C ${plus.x} ${plus.y + 3} ${bx0 + 3} ${by0 + 1.8} ${bx0 + 3} ${by0 + leadH + 1.2}`} fill="none" stroke="#d63b3b" stroke-width="0.7" stroke-linecap="round" />
  <path d={`M ${minus.x} ${minus.y} C ${minus.x} ${minus.y + 3} ${bx1 - 3} ${by0 + 1.8} ${bx1 - 3} ${by1 - 1.4}`} fill="none" stroke="#0c0d10" stroke-width="0.7" stroke-linecap="round" />
  <path d={`M ${minus.x} ${minus.y} C ${minus.x} ${minus.y + 3} ${bx1 - 3} ${by0 + 1.8} ${bx1 - 3} ${by1 - 1.4}`} fill="none" stroke="#ffffff" stroke-width="0.12" opacity="0.35" />
  <text x={plus.x - 1.4} y={plus.y + 1.0} font-size="2" font-weight="800" text-anchor="end" fill={C.ink} font-family="system-ui, sans-serif">+</text>
  <text x={minus.x + 1.4} y={minus.y + 1.0} font-size="2" font-weight="800" text-anchor="start" fill={C.ink} font-family="system-ui, sans-serif">&#8722;</text>
  <text x={bx1 - 1.2} y={by0 + 3.2} font-size="1.9" font-weight="700" text-anchor="end" fill={C.ink} font-family="system-ui, sans-serif" opacity="0.8">{label}</text>
{:else}
  <!-- CR2032 in a holder: round cell, plus tab over the top, minus contact below -->
  {@const cx = body.cx}
  {@const cy = by0 + body.h / 2 + 0.9}
  <rect x={bx0} y={by0} width={body.w} height={body.h} rx="1.4" fill="#8a93a3" opacity="0.2" stroke="#00000033" stroke-width="0.12" />
  <circle {cx} {cy} r="8.7" fill={C.holder} stroke="#000000aa" stroke-width="0.16" />
  <circle {cx} {cy} r="7.5" fill="#c9ced6" stroke="#00000066" stroke-width="0.14" />
  <circle {cx} {cy} r="6.1" fill="none" stroke="#9aa2ae" stroke-width="0.18" />
  <path d={`M ${cx - 6} ${cy - 3} A 6.7 6.7 0 0 1 ${cx + 1.5} ${cy - 6.5}`} fill="none" stroke="#ffffff" stroke-width="0.5" stroke-linecap="round" opacity="0.65" />
  <text x={cx} y={cy - 0.4} font-size="2.8" font-weight="800" text-anchor="middle" fill="#3a3f48" font-family="system-ui, sans-serif">CR2032</text>
  <text x={cx} y={cy + 2.9} font-size="2.1" font-weight="600" text-anchor="middle" fill="#3a3f48" font-family="system-ui, sans-serif">3V  +</text>
  <!-- tabs from the pins to the holder -->
  <path d={`M ${plus.x} ${plus.y} L ${plus.x} ${plus.y + 3.4} L ${cx - 5.2} ${cy - 5.0}`} fill="none" stroke="#d1a447" stroke-width="0.9" stroke-linecap="round" stroke-linejoin="round" />
  <path d={`M ${minus.x} ${minus.y} L ${minus.x} ${minus.y + 3.4} L ${cx + 5.2} ${cy - 5.0}`} fill="none" stroke="#d1a447" stroke-width="0.9" stroke-linecap="round" stroke-linejoin="round" />
  <text x={plus.x - 1.4} y={plus.y + 0.9} font-size="2" font-weight="800" text-anchor="end" fill={C.ink} font-family="system-ui, sans-serif" paint-order="stroke" stroke="#0008" stroke-width="0.35">+</text>
  <text x={minus.x + 1.4} y={minus.y + 0.9} font-size="2" font-weight="800" text-anchor="start" fill={C.ink} font-family="system-ui, sans-serif" paint-order="stroke" stroke="#0008" stroke-width="0.35">&#8722;</text>
{/if}
<!-- terminal voltage under load, for tests and inspection (no visual) -->
<g data-testid="battery-volts" data-volts={live === undefined ? '' : live.toFixed(3)} />
