<script lang="ts">
  // Art for a part that has no module of its own: a labelled grey box (pins are drawn by PartArt).
  // It is placeable, selectable and wireable like any other part.
  import type { ArtProps } from './types';
  let { def, body }: ArtProps = $props();
  const bx0 = $derived(body.cx - body.w / 2);
  const by0 = $derived(body.cy - body.h / 2);
  const label = $derived(def.display_name.length > 14 ? def.display_name.slice(0, 13) + '…' : def.display_name);
</script>

<rect x={bx0} y={by0} width={body.w} height={body.h} rx="0.6" fill="#8d93a3" opacity="0.8" />
<text x={body.cx} y={body.cy} font-size="1.4" text-anchor="middle" dominant-baseline="middle" class="lbl" data-testid="fallback-label">{label}</text>

<style>
  .lbl {
    font-family: var(--font);
    font-weight: 700;
    fill: #ffffff;
    pointer-events: none;
  }
</style>
