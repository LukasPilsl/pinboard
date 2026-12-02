<script module lang="ts">
  import { Grid3x3 } from '@lucide/svelte';
  import type { PartMeta } from './types';
  // 16 keys, one engine input each (`key_rRcC`). A generic input grabs the whole body, so the keys
  // are pressed by handlers inside this module and there are no inspector widgets.
  export const part: PartMeta = { icon: Grid3x3, body: { anchor: 'below', margin: 0.9 } };
</script>

<script lang="ts">
  import { sim } from '../sim/sim.svelte';
  import type { ArtProps } from './types';
  let { pins, body, inputs, id }: ArtProps = $props();
  const bx0 = $derived(body.cx - body.w / 2);
  const by0 = $derived(body.cy - body.h / 2);
  const LABELS = [
    ['1', '2', '3', 'A'],
    ['4', '5', '6', 'B'],
    ['7', '8', '9', 'C'],
    ['*', '0', '#', 'D'],
  ];
  const KEY = 7.6;
  const GAP = 1.5;
  const gridW = 4 * KEY + 3 * GAP;
  const gx0 = $derived(body.cx - gridW / 2);
  const gy0 = $derived(by0 + body.h - gridW - 1.6);
  const held = (r: number, c: number) => (inputs[`key_r${r}c${c}`] ?? 0) >= 0.5;

  function down(e: PointerEvent, r: number, c: number) {
    // Only while the simulation runs; otherwise the click selects / moves the part as usual.
    if (!sim.running || !id || e.button !== 0) return;
    e.stopPropagation();
    try {
      (e.currentTarget as Element).setPointerCapture(e.pointerId);
    } catch {
      // Synthetic or already-released pointer: the key is still released by pointerup/cancel.
    }
    sim.setInput(id, `key_r${r}c${c}`, 1);
  }
  function up(r: number, c: number) {
    if (id) sim.setInput(id, `key_r${r}c${c}`, 0);
  }
</script>

<rect x={bx0} y={by0} width={body.w} height={body.h} rx="1.2" fill="#3b414d" stroke="#00000066" stroke-width="0.15" />
<rect x={bx0 + 0.5} y={by0 + 0.5} width={body.w - 1} height={body.h - 1} rx="0.8" fill="none" stroke="#ffffff" stroke-opacity="0.12" stroke-width="0.15" />
<!-- pin captions under the header row -->
{#each pins as p}
  <text x={p.x} y={p.y + 2.3} font-size="1.15" text-anchor="middle" class="cap">{p.name.toUpperCase()}</text>
{/each}
{#each LABELS as row, ri}
  {#each row as label, ci}
    {@const r = ri + 1}
    {@const c = ci + 1}
    {@const down_ = held(r, c)}
    {@const x = gx0 + ci * (KEY + GAP)}
    {@const y = gy0 + ri * (KEY + GAP)}
    <g data-testid="keypad-key" data-key={`r${r}c${c}`} data-pressed={down_}>
      <rect {x} y={y + 0.4} width={KEY} height={KEY} rx="1" fill="#171a20" opacity="0.55" />
      <rect
        {x}
        y={down_ ? y + 0.4 : y}
        width={KEY}
        height={KEY}
        rx="1"
        fill={down_ ? '#e8a23a' : ci === 3 ? '#9fb7d6' : '#e3e7ee'}
        stroke="#00000066"
        stroke-width="0.15"
        class:live={sim.running}
        onpointerdown={(e) => down(e, r, c)}
        onpointerup={() => up(r, c)}
        onpointercancel={() => up(r, c)}
        onlostpointercapture={() => up(r, c)}
        role="button"
        tabindex="-1"
        aria-pressed={down_}
        aria-label={`Key ${label}`}
        data-testid="keypad-hit"
        data-key={`r${r}c${c}`}
      />
      <text x={x + KEY / 2} y={(down_ ? y + 0.4 : y) + KEY / 2 + 0.2} font-size="3.2" text-anchor="middle" dominant-baseline="middle" class="key">{label}</text>
    </g>
  {/each}
{/each}

<style>
  .cap {
    font-family: var(--font);
    font-weight: 700;
    fill: #f2f6f7;
    opacity: 0.8;
    pointer-events: none;
    user-select: none;
  }
  .key {
    font-family: var(--font);
    font-weight: 700;
    fill: #232830;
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
