<script lang="ts">
  import { onMount } from 'svelte';
  import { FolderOpen, Clock } from '@lucide/svelte';
  import { listBoards, type BoardInfo } from '../api';
  import { theme, toggleTheme } from '../theme.svelte';
  import { Sun, Moon } from '@lucide/svelte';
  import BoardCard from './BoardCard.svelte';
  import Logo from './Logo.svelte';
  import IconButton from './IconButton.svelte';

  let { onpick }: { onpick: (b: BoardInfo) => void } = $props();
  let boards = $state<BoardInfo[]>([]);
  onMount(async () => (boards = await listBoards()));
</script>

<div class="start" data-testid="start-screen">
  <div class="theme">
    <IconButton
      icon={theme.value === 'dark' ? Sun : Moon}
      label="Toggle theme"
      onclick={toggleTheme}
    />
  </div>
  <section class="hero">
    <Logo />
    <h1>Pinboard</h1>
    <p>Pick a board to start building.</p>
  </section>

  <section class="cards">
    {#each boards as b, i (b.id)}
      <div class="slot" style="animation-delay:{i * 70}ms"><BoardCard board={b} {onpick} /></div>
    {/each}
  </section>

  <section class="lower">
    <div class="recent">
      <h2><Clock size={14} />Recent projects</h2>
      <div class="empty">No recent projects yet</div>
    </div>
    <IconButton icon={FolderOpen} label="Open project" text="Open project" variant="primary" />
  </section>
</div>

<style>
  .start {
    height: 100%;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 36px;
    padding: 32px;
    background:
      radial-gradient(900px 480px at 50% -10%, var(--accent-soft), transparent 70%),
      var(--bg);
  }
  .theme {
    position: absolute;
    top: 14px;
    right: 14px;
  }
  .hero {
    text-align: center;
    animation: fade-up 0.4s var(--ease) both;
  }
  .hero :global(svg) {
    width: 44px;
    height: 44px;
    border-radius: 12px;
    box-shadow: var(--shadow-md);
  }
  h1 {
    margin: 12px 0 4px;
    font-size: 30px;
    font-weight: 700;
    letter-spacing: -0.02em;
  }
  .hero p {
    margin: 0;
    color: var(--text-2);
    font-size: 14px;
  }
  .cards {
    display: flex;
    gap: 24px;
    flex-wrap: wrap;
    justify-content: center;
  }
  .slot {
    animation: fade-up 0.45s var(--ease) both;
  }
  .lower {
    display: flex;
    align-items: center;
    gap: 24px;
    width: min(584px, 100%);
    padding: 16px 18px;
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    box-shadow: var(--shadow-sm);
    animation: fade-up 0.5s var(--ease) 0.15s both;
  }
  .recent {
    flex: 1;
  }
  h2 {
    display: flex;
    align-items: center;
    gap: 6px;
    margin: 0 0 6px;
    font-size: 11px;
    font-weight: 650;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--text-3);
  }
  .empty {
    color: var(--text-3);
  }
</style>
