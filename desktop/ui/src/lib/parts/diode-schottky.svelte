<script module lang="ts">
  import { ChevronsRight } from '@lucide/svelte';
  import type { PartMeta } from './types';
  export const part: PartMeta = { icon: ChevronsRight };
</script>

<script lang="ts">
  import { axialDiode } from './glass-diode';
  import type { ArtProps } from './types';
  let { pins, body }: ArtProps = $props();
  const g = $derived(axialDiode(body, pins));
  // 1N5819 class: black plastic body (DO-41 style), silver cathode band.
  const PLASTIC = '#2b2e35';
  const SILVER = '#c8ccd3';
</script>

<line x1={g.x0} y1="0" x2={g.x1} y2="0" stroke="#b9bfca" stroke-width="0.45" />
<rect x={g.bodyX} y={g.bodyY} width={g.bodyW} height={g.bodyH} rx={g.r} fill={PLASTIC} stroke="#00000066" stroke-width="0.14" />
<rect x={g.bodyX + 0.6} y={g.bodyY + 0.3} width={g.bodyW - 1.2} height="0.3" rx="0.15" fill="#ffffff" opacity="0.18" />
<rect x={g.bodyX + 0.6} y={g.bodyY + g.bodyH - 0.6} width={g.bodyW - 1.2} height="0.3" rx="0.15" fill="#000000" opacity="0.3" />
<rect x={g.bandX} y={g.bodyY} width={g.bandW} height={g.bodyH} fill={SILVER} />
