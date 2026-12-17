<script lang="ts">
  import { onMount } from 'svelte';
  import { getBoard, type BoardInfo } from '../api';
  import type { BoardData } from '../board';
  import BoardArt from './canvas/BoardArt.svelte';
  import { boardPins } from './canvas/pins';

  let { board, onpick }: { board: BoardInfo; onpick: (b: BoardInfo) => void } = $props();
  let data = $state<BoardData | null>(null);
  onMount(async () => {
    try {
      data = await getBoard(board.id);
    } catch {
      data = null;
    }
  });

  // The same renderer as the canvas, fitted to the board outline.
  const box = $derived.by(() => {
    const outline = data?.art.layers.flatMap((l) => l.shapes).find((s) => s.t === 'polygon');
    const pts = (outline?.points ?? [[0, 0], [data?.art.width_mm ?? 100, data?.art.height_mm ?? 60]]) as number[][];
    const xs = pts.map((p) => p[0]);
    const ys = pts.map((p) => p[1]);
    const pad = 3;
    const x = Math.min(...xs) - pad;
    const y = Math.min(...ys) - pad;
    return { x, y, w: Math.max(...xs) + pad - x, h: Math.max(...ys) + pad - y };
  });
  const pins = $derived(data ? boardPins(data) : []);

  const facts = $derived.by(() => {
    const t = data?.board as unknown as Record<string, any> | undefined;
    if (!t) return board.mcu;
    const flashKb = t.memory?.flash_bytes ? Math.round(t.memory.flash_bytes / 1024) : null;
    return [
      t.mcu ?? board.mcu,
      t.clock_hz ? `${+(t.clock_hz / 1e6).toFixed(2)} MHz` : null,
      t.digital_pins ? `${t.digital_pins} digital` : null,
      t.analog_pins ? `${t.analog_pins} analog` : null,
      flashKb ? `${flashKb} KB flash` : null,
    ]
      .filter(Boolean)
      .join(' · ');
  });
</script>

<button class="card" data-testid="board-{board.id}" onclick={() => onpick(board)}>
  <div class="art" aria-hidden="true">
    {#if data}
      <svg viewBox="{box.x} {box.y} {box.w} {box.h}" preserveAspectRatio="xMidYMid meet">
        <BoardArt {data} {pins} k={4} leds={{ ON: true }} />
      </svg>
    {/if}
  </div>
  <div class="meta">
    <h3>{board.name}</h3>
    {#if board.compat}<p class="compat">{board.compat}</p>{/if}
    <p class="facts" data-testid="board-facts-{board.id}">{facts}</p>
  </div>
</button>

<style>
  .card {
    display: flex;
    flex-direction: column;
    gap: var(--sp-4);
    width: 360px;
    max-width: 100%;
    box-sizing: border-box;
    padding: var(--sp-3);
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    text-align: left;
    transition: border-color var(--dur) var(--ease), box-shadow var(--dur) var(--ease);
  }
  .card:hover {
    border-color: var(--border-strong);
    box-shadow: var(--shadow-pop);
  }
  .art {
    display: grid;
    place-items: center;
    height: 190px;
    padding: var(--sp-3);
    box-sizing: border-box;
    border-radius: var(--radius-md);
    background: var(--canvas);
  }
  svg {
    width: 100%;
    height: 100%;
  }
  .meta {
    padding: 0 var(--sp-1) var(--sp-1);
  }
  h3 {
    margin: 0;
    font-size: var(--fs-lg);
    font-weight: 600;
  }
  p {
    margin: 0;
  }
  .compat {
    margin-top: 2px;
    color: var(--text-2);
    font-size: var(--fs-sm);
  }
  .facts {
    margin-top: var(--sp-2);
    color: var(--text-3);
    font-size: var(--fs-xs);
    font-variant-numeric: tabular-nums;
  }
</style>
