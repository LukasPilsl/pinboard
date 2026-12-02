<script module lang="ts">
  /** Segment names in drawing order. */
  export const SEGMENTS = ['a', 'b', 'c', 'd', 'e', 'f', 'g', 'dp'] as const;
  export type Seg = (typeof SEGMENTS)[number];

  /**
   * Perceived intensity 0..1 from an averaged brightness level (I / I_max). A segment at 9 mA of a
   * 20 mA rating, and one lit a quarter of the time by multiplexing, both read as clearly on, as
   * on a real display (the eye's response is compressive).
   */
  export const intensity = (level: number): number => (level <= 0.004 ? 0 : Math.min(1, Math.pow(level / 0.4, 0.55)));
</script>

<script lang="ts">
  // One slanted-free 7-segment character: six hexagonal bars, the middle bar and a round decimal
  // point. Centred on (cx, cy); `gw` x `gh` is the glyph box without the decimal point.
  let { cx, cy, gw, gh, t, levels, uid }: { cx: number; cy: number; gw: number; gh: number; t: number; levels: Partial<Record<Seg, number>>; uid: string } = $props();

  const GAP = 0.2;
  const OFF = '#3a2024'; // unlit segment
  const ON = '#ff3b30';
  const CORE = '#ffb4a0';

  const xl = $derived(cx - gw / 2 + t / 2); // centre line of f / e
  const xr = $derived(cx + gw / 2 - t / 2); // centre line of b / c
  const yt = $derived(cy - gh / 2 + t / 2); // centre line of a
  const yb = $derived(cy + gh / 2 - t / 2); // centre line of d
  const ym = $derived(cy);
  const h = $derived(t / 2);

  const hex = (x0: number, y0: number, x1: number, y1: number) => {
    // Hexagon with tips at (x0,y0) and (x1,y1) and half-thickness h across the bar.
    const p =
      y0 === y1
        ? [[x0, y0], [x0 + h, y0 - h], [x1 - h, y0 - h], [x1, y1], [x1 - h, y0 + h], [x0 + h, y0 + h]]
        : [[x0, y0], [x0 + h, y0 + h], [x0 + h, y1 - h], [x1, y1], [x0 - h, y1 - h], [x0 - h, y0 + h]];
    return p.map((q) => q.join(',')).join(' ');
  };
  const e = $derived(h + GAP);
  const paths = $derived<Record<Exclude<Seg, 'dp'>, string>>({
    a: hex(xl + e, yt, xr - e, yt),
    g: hex(xl + e, ym, xr - e, ym),
    d: hex(xl + e, yb, xr - e, yb),
    f: hex(xl, yt + e, xl, ym - e),
    e: hex(xl, ym + e, xl, yb - e),
    b: hex(xr, yt + e, xr, ym - e),
    c: hex(xr, ym + e, xr, yb - e),
  });
  const dp = $derived({ x: cx + gw / 2 + t * 1.15, y: cy + gh / 2 - t * 0.42, r: t * 0.55 });
  const lit = (s: Seg) => intensity(levels[s] ?? 0);
</script>

<defs>
  <filter id="seg-glow-{uid}" x="-80%" y="-80%" width="260%" height="260%">
    <feGaussianBlur stdDeviation={t * 0.55} />
  </filter>
</defs>

{#each Object.entries(paths) as [s, pts]}
  <polygon points={pts} fill={OFF} data-seg={s} />
{/each}
<circle cx={dp.x} cy={dp.y} r={dp.r} fill={OFF} data-seg="dp" />

<!-- glow under the lit bars, then the bars themselves -->
{#each Object.entries(paths) as [s, pts]}
  {#if lit(s as Seg) > 0}
    <polygon points={pts} fill={ON} opacity={0.75 * lit(s as Seg)} filter="url(#seg-glow-{uid})" />
  {/if}
{/each}
{#if lit('dp') > 0}
  <circle cx={dp.x} cy={dp.y} r={dp.r} fill={ON} opacity={0.75 * lit('dp')} filter="url(#seg-glow-{uid})" />
{/if}
{#each Object.entries(paths) as [s, pts]}
  {#if lit(s as Seg) > 0}
    <polygon points={pts} fill={ON} opacity={lit(s as Seg)} data-seg-lit={s} data-level={lit(s as Seg).toFixed(2)} />
    <polygon points={pts} fill="none" stroke={CORE} stroke-width={t * 0.14} stroke-linejoin="round" opacity={0.5 * lit(s as Seg) ** 2} />
  {/if}
{/each}
{#if lit('dp') > 0}
  <circle cx={dp.x} cy={dp.y} r={dp.r} fill={ON} opacity={lit('dp')} data-seg-lit="dp" data-level={lit('dp').toFixed(2)} />
  <circle cx={dp.x} cy={dp.y} r={dp.r * 0.55} fill={CORE} opacity={0.5 * lit('dp') ** 2} />
{/if}
