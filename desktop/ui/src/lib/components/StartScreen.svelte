<script lang="ts">
  import { onMount } from 'svelte';
  import { FolderOpen, Clock, X, TriangleAlert } from '@lucide/svelte';
  import { boardDisplayName, dialogPickProject, listBoards, type BoardInfo } from '../api';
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
    {#each boards as b (b.id)}
      <div class="slot"><BoardCard board={b} {onpick} /></div>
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
                <span class="meta">{[boardDisplayName(r.controller), ago(r.openedAt)].filter(Boolean).join(' · ')}</span>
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
    justify-content: safe center;
    gap: 32px;
    padding: var(--sp-5);
    overflow-y: auto;
    background: var(--bg);
  }
  .theme {
    position: absolute;
    top: var(--sp-2);
    right: var(--sp-2);
  }
  .hero {
    text-align: center;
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
    margin: 0 auto var(--sp-2);
  }
  .hero p {
    margin: 0;
    color: var(--text-2);
    font-size: var(--fs-md);
  }
  .cards {
    display: flex;
    gap: var(--sp-4);
    flex-wrap: wrap;
    justify-content: center;
  }
  .lower {
    display: flex;
    align-items: flex-start;
    gap: var(--sp-4);
    width: min(704px, 100%);
    box-sizing: border-box;
    padding: var(--sp-4) var(--sp-5);
    border: 1px solid var(--border);
    background: var(--surface);
    border-radius: var(--radius-lg);
  }
  .recent {
    flex: 1;
  }
  h2 {
    display: flex;
    align-items: center;
    gap: 6px;
    margin: 0 0 var(--sp-3);
    font-size: var(--fs-xs);
    font-weight: 600;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--text-2);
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
    gap: var(--sp-1);
  }
  li {
    display: flex;
    align-items: center;
    border-radius: var(--radius-md);
    transition: background var(--dur) var(--ease);
  }
  li:hover {
    background: var(--surface-hover);
  }
  .item {
    flex: 1;
    min-width: 0;
    display: grid;
    grid-template-columns: 1fr auto;
    column-gap: var(--sp-3);
    padding: var(--sp-2);
    text-align: left;
  }
  .nm {
    font-weight: 600;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .meta {
    color: var(--text-2);
    font-size: var(--fs-sm);
    text-align: right;
  }
  .path {
    grid-column: 1 / -1;
    color: var(--text-3);
    font-size: var(--fs-sm);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    display: flex;
    align-items: center;
    gap: 4px;
  }
  li.missing .item {
    opacity: 0.6;
    cursor: default;
  }
  li.missing .path {
    color: var(--danger);
  }
  .rm {
    flex: none;
    width: 24px;
    height: 24px;
    margin-right: 4px;
    display: grid;
    place-items: center;
    border-radius: var(--radius-sm);
    color: var(--text-2);
  }
  .rm:hover {
    background: var(--field);
    color: var(--danger);
  }
</style>
