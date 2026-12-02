<script lang="ts">
  import type { BoardInfo } from '../api';
  import { CARD_ART, PALETTES } from './canvas/artStyle';

  let { board, onpick }: { board: BoardInfo; onpick: (b: BoardInfo) => void } = $props();
  const mega = $derived(board.id.startsWith('mega'));
  const pal = $derived(PALETTES[board.id] ?? PALETTES.uno);
  const w = $derived(mega ? 188 : 150);
  const n = $derived(mega ? 14 : 10);
</script>

<button class="card" data-testid="board-{board.id}" onclick={() => onpick(board)}>
  <div class="art">
    <!-- flat board illustration in the board's real colours -->
    <svg viewBox="0 0 200 110" aria-hidden="true">
      <rect x="6" y="8" width={w} height="94" rx="6" fill={pal.top} stroke={pal.edge} stroke-width="2" />
      <rect x="6" y="30" width="30" height="34" rx="2" fill={CARD_ART.usb} />
      <rect x="6" y="74" width="22" height="20" rx="2" fill={CARD_ART.header} />
      <rect x={mega ? 100 : 80} y="44" width={mega ? 56 : 44} height="22" rx="2" fill={CARD_ART.chip} />
      <circle cx={w - 8} cy="20" r="3" fill={CARD_ART.led} />
      <rect x="44" y="11" width={n * 10 + 2} height="9" rx="1" fill={CARD_ART.header} />
      <rect x="44" y="90" width={n * 10 + 2} height="9" rx="1" fill={CARD_ART.header} />
      {#each Array(n) as _, i}
        <rect x={47 + i * 10} y="13" width="4" height="5" rx="0.5" fill={CARD_ART.pad} />
        <rect x={47 + i * 10} y="92" width="4" height="5" rx="0.5" fill={CARD_ART.pad} />
      {/each}
    </svg>
  </div>
  <div class="meta">
    <h3>{board.name}</h3>
    <p>{board.mcu}</p>
  </div>
</button>

<style>
  .card {
    display: flex;
    flex-direction: column;
    gap: var(--sp-3);
    width: 280px;
    padding: var(--sp-3);
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    text-align: left;
  }
  .card:hover {
    border-color: var(--accent);
    background: var(--surface-2);
  }
  .art {
    display: grid;
    place-items: center;
    height: 140px;
    border-radius: var(--radius-md);
    background: var(--canvas);
    border: 1px solid var(--border);
  }
  svg {
    width: 82%;
  }
  .meta {
    padding: 0 var(--sp-1);
  }
  h3 {
    margin: 0;
    font-size: var(--fs-lg);
    font-weight: 600;
  }
  p {
    margin: 2px 0 0;
    color: var(--text-2);
    font-size: var(--fs-sm);
  }
</style>
