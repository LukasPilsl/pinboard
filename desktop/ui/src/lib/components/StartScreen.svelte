<script lang="ts">
  import { onMount } from 'svelte';
  import { FolderOpen, Clock, X, TriangleAlert } from '@lucide/svelte';
  import { dialogPickProject, listBoards, type BoardInfo } from '../api';
  import { session } from '../project/session.svelte';
  import { ago } from '../project/recents';
  import { parentOf } from '../project/validate';
  import { theme, toggleTheme } from '../theme.svelte';
  import { Sun, Moon } from '@lucide/svelte';
  import BoardCard from './BoardCard.svelte';
  import Logo from './Logo.svelte';
  import IconButton from './IconButton.svelte';

  let { onpick }: { onpick: (b: BoardInfo) => void } = $props();
  let boards = $state<BoardInfo[]>([]);
  const CTRL: Record<string, string> = { uno: 'Arduino Uno', mega2560: 'Arduino Mega 2560' };
  onMount(async () => {
    void session.refreshRecents();
    boards = await listBoards();
  });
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
    <Logo variant="horizontal" size={64} />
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
      {#if session.recents.length}
        <ul data-testid="recent-list">
          {#each session.recents.slice(0, 5) as r (r.path)}
            <li class:missing={r.missing}>
              <button class="item" disabled={r.missing} onclick={() => session.openRecent(r.path)} data-testid="recent-{r.name}">
                <span class="nm">{r.name}</span>
                <span class="meta">{[CTRL[r.controller] ?? r.controller, ago(r.openedAt)].filter(Boolean).join(' · ')}</span>
                <span class="path" title={r.path}>{#if r.missing}<TriangleAlert size={11} />Folder not found,&nbsp;{/if}{parentOf(parentOf(r.path))}</span>
              </button>
              {#if r.missing}
                <button class="rm" title="Remove from list" aria-label="Remove {r.name} from recent" onclick={() => session.removeRecent(r.path)} data-testid="remove-{r.name}"><X size={14} /></button>
              {/if}
            </li>
          {/each}
        </ul>
      {:else}
        <div class="empty">No recent projects yet</div>
      {/if}
    </div>
    <IconButton icon={FolderOpen} label="Open project" text="Open project" variant="primary" onclick={() => session.openDialog(dialogPickProject)} />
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
  h1 {
    /* visually hidden: the lockup shows the name */
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }
  .hero :global(.logo) {
    margin: 0 auto 10px;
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
    align-items: flex-start;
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
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  li {
    display: flex;
    align-items: center;
    border-radius: var(--radius-sm);
  }
  li:hover {
    background: var(--surface-hover);
  }
  .item {
    flex: 1;
    min-width: 0;
    display: grid;
    grid-template-columns: 1fr auto;
    column-gap: 12px;
    padding: 6px 8px;
    text-align: left;
  }
  .nm {
    font-weight: 600;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .meta {
    color: var(--text-3);
    font-size: 12px;
    text-align: right;
  }
  .path {
    grid-column: 1 / -1;
    color: var(--text-3);
    font-size: 11.5px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    display: flex;
    align-items: center;
    gap: 4px;
  }
  li.missing .item {
    opacity: 0.5;
    cursor: default;
  }
  li.missing .path {
    color: var(--danger);
  }
  .rm {
    flex: none;
    width: 26px;
    height: 26px;
    margin-right: 4px;
    display: grid;
    place-items: center;
    border-radius: 6px;
    color: var(--text-2);
  }
  .rm:hover {
    background: var(--surface-2);
    color: var(--danger);
  }
</style>
