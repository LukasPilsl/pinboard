<script module lang="ts">
  import { Binary } from '@lucide/svelte';
  import type { PartMeta } from './types';
  export const part: PartMeta = { icon: Binary };
</script>

<script lang="ts">
  // 0.56 inch single-digit red display, common cathode or anode (same art: polarity is in the pins).
  import { R_BODY } from '../components/canvas/artStyle';
  import Digit, { SEGMENTS } from './seven/Digit.svelte';
  import type { ArtProps } from './types';
  let { body, outputs, id }: ArtProps = $props();
  const out = $derived(outputs);
  const levels = $derived(Object.fromEntries(SEGMENTS.map((s) => [s, out[`seg_${s}`] ?? 0])));
  const bx0 = $derived(body.cx - body.w / 2);
  const by0 = $derived(body.cy - body.h / 2);
  const INSET = 1.0;
</script>

<rect x={bx0} y={by0} width={body.w} height={body.h} rx={R_BODY} fill="#23262d" stroke="#00000066" stroke-width="0.18" />
<rect x={bx0 + 0.2} y={by0 + 0.2} width={body.w - 0.4} height="0.5" rx="0.25" fill="#ffffff" opacity="0.1" />
<rect x={bx0 + INSET} y={by0 + INSET} width={body.w - 2 * INSET} height={body.h - 2 * INSET} rx="0.5" fill="#0d0e11" stroke="#000000" stroke-width="0.15" />
<Digit cx={body.cx - 0.9} cy={body.cy} gw={7.0} gh={13.4} t={1.5} {levels} uid={id ?? 'ghost'} />
