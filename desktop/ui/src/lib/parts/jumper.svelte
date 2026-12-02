<script lang="ts">
  // Jumper wire: the plain grey body (hidden from the palette; wires are a tool).
  import type { ArtProps } from './types';
  let { body }: ArtProps = $props();
</script>

<rect x={body.cx - body.w / 2} y={body.cy - body.h / 2} width={body.w} height={body.h} rx="0.6" fill="#8d93a3" opacity="0.8" />
