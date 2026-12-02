<script module lang="ts">
  import { ToggleRight } from '@lucide/svelte';
  import type { InputDef, PartMeta } from './types';
  /**
   * Eight positions, each its own input `sw1`..`sw8`. The sliders are clicked inside this module
   * (one generic grab per part cannot tell eight sliders apart); the descriptors here only add the
   * inspector checkboxes and the default values. `grab.r < 0` never grabs on the canvas.
   */
  const inputs: InputDef[] = Array.from({ length: 8 }, (_, i) => ({
    name: `sw${i + 1}`,
    label: `DIP position ${i + 1}`,
    min: 0,
    max: 1,
    default: 0,
    gesture: 'toggle',
    grab: { r: -1 },
  }));
  export const part: PartMeta = { icon: ToggleRight, inputs };
</script>

<script lang="ts">
  import { sim } from '../sim/sim.svelte';
  import type { ArtProps } from './types';
  let { pins, body, inputs: values, id }: ArtProps = $props();
  const bx0 = $derived(body.cx - body.w / 2);
  const by0 = $derived(body.cy - body.h / 2);
  const xs = $derived(pins.slice(0, 8).map((p) => p.x));
  const yTop = $derived(pins[0].y);
  const yBot = $derived(pins[8].y);
  // The slot sits between the two pin rows; the knob rests at the "on" end (row a) or the off end.
  const slotY0 = $derived(yTop + 2.1);
  const slotY1 = $derived(yBot - 2.1);
  const KNOB_H = 1.7;
  const on = (n: number) => (values[`sw${n}`] ?? 0) >= 0.5;

  function flip(e: PointerEvent, n: number) {
    // Only while the simulation runs; otherwise the click selects / moves the part as usual.
    if (!sim.running || !id || e.button !== 0) return;
    e.stopPropagation();
    sim.setInput(id, `sw${n}`, on(n) ? 0 : 1);
  }
</script>

<rect x={bx0} y={by0} width={body.w} height={body.h} rx="0.6" fill="#2864b4" stroke="#00000066" stroke-width="0.15" />
<rect x={bx0 + 0.35} y={by0 + 0.35} width={body.w - 0.7} height={body.h - 0.7} rx="0.35" fill="none" stroke="#ffffff" stroke-opacity="0.18" stroke-width="0.12" />
{#each xs as x, i}
  {@const n = i + 1}
  <g data-testid="dip-slot" data-pos={n} data-on={on(n)}>
    <rect x={x - 0.95} y={slotY0} width="1.9" height={slotY1 - slotY0} rx="0.45" fill={on(n) ? '#14301f' : '#0f1620'} stroke="#00000088" stroke-width="0.1" />
    <rect
      x={x - 0.78}
      y={on(n) ? slotY0 + 0.12 : slotY1 - KNOB_H - 0.12}
      width="1.56"
      height={KNOB_H}
      rx="0.35"
      fill={on(n) ? '#f4f6f8' : '#c9ced6'}
      stroke="#00000066"
      stroke-width="0.1"
    />
    <rect x={x - 0.5} y={on(n) ? slotY0 + 0.5 : slotY1 - KNOB_H + 0.2} width="1" height="0.14" fill="#00000033" />
    <text {x} y={yTop + 1.45} font-size="1" text-anchor="middle" class="num">{n}</text>
    <!-- Click target: the whole slot column, wider than the slot so it works at low zoom. -->
    <rect
      x={x - 1.2}
      y={slotY0 - 0.5}
      width="2.4"
      height={slotY1 - slotY0 + 1}
      fill="transparent"
      class:live={sim.running}
      onpointerdown={(e) => flip(e, n)}
      role="switch"
      tabindex="-1"
      aria-checked={on(n)}
      aria-label={`DIP position ${n}`}
      data-testid="dip-hit"
      data-pos={n}
    />
  </g>
{/each}

<style>
  .num {
    font-family: var(--font);
    font-weight: 700;
    fill: #f2f6f7;
    pointer-events: none;
    user-select: none;
  }
  .live {
    cursor: pointer;
  }
  rect:focus {
    outline: none;
  }
</style>
