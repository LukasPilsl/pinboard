<script module lang="ts">
  import { Shield } from '@lucide/svelte';
  import type { PartMeta } from './types';
  export const part: PartMeta = { icon: Shield };
</script>

<script lang="ts">
  import { axialDiode } from './glass-diode';
  import type { ArtProps } from './types';
  let { pins, body }: ArtProps = $props();
  const g = $derived(axialDiode(body, pins));
  // 5V1 zener: clear glass body (pale blue-grey tint), black cathode band.
  const GLASS = '#d4e4ea';
  const BAND = '#1c1d22';
</script>

<line x1={g.x0} y1="0" x2={g.x1} y2="0" stroke="#b9bfca" stroke-width="0.45" />
<rect x={g.bodyX} y={g.bodyY} width={g.bodyW} height={g.bodyH} rx={g.r} fill={GLASS} fill-opacity="0.92" stroke="#5d6b72" stroke-width="0.16" />
<rect x={g.bodyX + 0.6} y={g.bodyY + 0.35} width={g.bodyW - 1.2} height="0.4" rx="0.2" fill="#ffffff" opacity="0.7" />
<rect x={g.bodyX + 0.6} y={g.bodyY + g.bodyH - 0.7} width={g.bodyW - 1.2} height="0.35" rx="0.17" fill="#5d6b72" opacity="0.18" />
<rect x={g.bandX} y={g.bodyY} width={g.bandW} height={g.bodyH} fill={BAND} />
