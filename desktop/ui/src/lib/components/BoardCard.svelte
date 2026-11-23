<script lang="ts">
  import type { BoardInfo } from '../api';

  let { board, onpick }: { board: BoardInfo; onpick: (b: BoardInfo) => void } = $props();
  const mega = $derived(board.id.startsWith('mega'));
</script>

<button class="card" data-testid="board-{board.id}" onclick={() => onpick(board)}>
  <div class="art">
    <!-- placeholder illustration -->
    <svg viewBox="0 0 200 110" aria-hidden="true">
      <rect x="6" y="8" width={mega ? 188 : 150} height="94" rx="10" fill="var(--accent)" opacity="0.9" />
      <rect x="18" y="20" width="26" height="30" rx="3" fill="var(--surface-2)" opacity="0.85" />
      <rect x={mega ? 100 : 80} y="42" width={mega ? 44 : 34} height="28" rx="3" fill="#1b1e27" />
      {#each Array(mega ? 14 : 9) as _, i}
        <rect x={30 + i * (mega ? 11 : 11)} y="12" width="6" height="6" rx="1" fill="var(--surface)" opacity="0.8" />
      {/each}
      {#each Array(mega ? 14 : 9) as _, i}
        <rect x={30 + i * 11} y="90" width="6" height="6" rx="1" fill="var(--surface)" opacity="0.8" />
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
    gap: 16px;
    width: 280px;
    padding: 14px 14px 18px;
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    box-shadow: var(--shadow-md);
    text-align: left;
    transition: transform 0.25s var(--ease), box-shadow 0.25s var(--ease), border-color 0.25s var(--ease);
  }
  .card:hover {
    transform: translateY(-4px);
    box-shadow: var(--shadow-lg);
    border-color: var(--accent);
  }
  .card:active {
    transform: translateY(-1px);
  }
  .art {
    display: grid;
    place-items: center;
    height: 150px;
    border-radius: 14px;
    background: var(--accent-soft);
  }
  svg {
    width: 80%;
  }
  .meta {
    padding: 0 6px;
  }
  h3 {
    margin: 0;
    font-size: 16px;
    font-weight: 650;
  }
  p {
    margin: 2px 0 0;
    color: var(--text-3);
  }
</style>
