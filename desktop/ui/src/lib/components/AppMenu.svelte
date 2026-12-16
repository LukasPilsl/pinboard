<script lang="ts">
  import { ChevronDown, ChevronRight, FilePlus, FolderOpen, Save, LayoutTemplate, BookOpen, Cpu, Home, Info } from '@lucide/svelte';
  import { Pencil, Copy, Clock } from '@lucide/svelte';
  import { tick } from 'svelte';
  import Logo from './Logo.svelte';
  import AboutDialog from './AboutDialog.svelte';
  import { dialogPickProject, TEMPLATES } from '../api';
  import { session } from '../project/session.svelte';
  import { ago } from '../project/recents';

  let { onhome: _onhome, ontemplate, onloadhex }: { onhome?: () => void; ontemplate?: (id: string) => void; onloadhex?: () => void } = $props();
  let open = $state(false);
  let about = $state(false);
  let root: HTMLElement;
  let trigger: HTMLButtonElement;

  const MOD = typeof navigator !== 'undefined' && /Mac|iPhone|iPad/.test(navigator.platform) ? '⌘' : 'Ctrl+';

  function onwindow(e: MouseEvent) {
    if (open && !root.contains(e.target as Node)) open = false;
  }
  function onkey(e: KeyboardEvent) {
    if (e.key === 'Escape') open = false;
  }
  async function closeAbout() {
    about = false;
    await tick();
    trigger?.focus(); // the menu item that opened About is gone: return focus to the menu button
  }
  function pick(fn?: () => void) {
    open = false;
    fn?.();
  }
</script>

<svelte:window onclick={onwindow} onkeydown={onkey} />

<div class="wrap" bind:this={root}>
  <button class="trigger" bind:this={trigger} class:open data-testid="menu-button" aria-haspopup="menu" aria-expanded={open} onclick={() => (open = !open)}>
    <Logo />
    <ChevronDown size={14} />
  </button>

  {#if open}
    <div class="menu" role="menu">
      <button role="menuitem" data-testid="menu-new" onclick={() => pick(session.newProject)}><FilePlus size={16} />New project…<kbd>{MOD}N</kbd></button>
      <button role="menuitem" data-testid="menu-open" onclick={() => pick(() => session.openDialog(dialogPickProject))}><FolderOpen size={16} />Open project…<kbd>{MOD}O</kbd></button>
      <div class="sub">
        <button role="menuitem" aria-haspopup="menu" data-testid="menu-recent" onclick={() => void session.refreshRecents()} onmouseenter={() => void session.refreshRecents()}><Clock size={16} />Open recent<ChevronRight size={14} class="chev" /></button>
        <div class="flyout wide" role="menu" data-testid="recent-flyout">
          {#each session.recents.slice(0, 8) as r (r.path)}
            <button role="menuitem" disabled={r.missing} class:missing={r.missing} onclick={() => pick(() => session.openRecent(r.path))}>
              <span class="rn">{r.name}</span><span class="rm">{r.missing ? 'not found' : ago(r.openedAt)}</span>
            </button>
          {:else}
            <div class="none">No recent projects</div>
          {/each}
        </div>
      </div>
      <button role="menuitem" data-testid="menu-save" onclick={() => pick(() => void session.save())}><Save size={16} />Save<kbd>{MOD}S</kbd></button>
      <button role="menuitem" data-testid="menu-saveas" onclick={() => pick(session.saveAs)}><Copy size={16} />Save as…</button>
      <button role="menuitem" data-testid="menu-rename" disabled={!session.info} onclick={() => pick(session.rename)}><Pencil size={16} />Rename project…</button>
      <div class="sep"></div>
      <div class="sub">
        <button role="menuitem" aria-haspopup="menu"><LayoutTemplate size={16} />Templates<ChevronRight size={14} class="chev" /></button>
        <div class="flyout" role="menu">
          {#each TEMPLATES as t (t.id)}
            <button role="menuitem" data-testid={`menu-template-${t.id}`} onclick={() => pick(() => ontemplate?.(t.id))}>{t.name}</button>
          {/each}
        </div>
      </div>
      <button role="menuitem" onclick={() => pick()}><BookOpen size={16} />Examples</button>
      <button role="menuitem" data-testid="menu-load-hex" onclick={() => pick(onloadhex)}><Cpu size={16} />Load hex…</button>
      <div class="sep"></div>
      <button role="menuitem" data-testid="menu-home" onclick={() => pick(session.backToStart)}><Home size={16} />Back to start screen</button>
      <button role="menuitem" data-testid="menu-about" onclick={() => pick(() => (about = true))}><Info size={16} />About Pinboard</button>
    </div>
  {/if}
</div>

{#if about}<AboutDialog onclose={closeAbout} />{/if}

<style>
  .wrap {
    position: relative;
  }
  .trigger {
    display: flex;
    align-items: center;
    gap: 4px;
    height: var(--ctl-h);
    padding: 0 6px;
    border-radius: var(--radius-md);
    color: var(--text-3);
    transition: background var(--dur) var(--ease);
  }
  .trigger:hover,
  .trigger.open {
    background: var(--surface-hover);
  }
  .menu {
    position: absolute;
    top: calc(100% + 4px);
    left: 0;
    width: 248px;
    padding: var(--sp-2);
    background: var(--surface);
    border-radius: var(--radius-lg);
    box-shadow: var(--shadow-pop);
    z-index: 50;
  }
  .menu button {
    display: flex;
    align-items: center;
    gap: var(--sp-2);
    width: 100%;
    height: var(--ctl-h);
    padding: 0 var(--sp-2);
    border-radius: var(--radius-md);
    text-align: left;
    transition: background var(--dur) var(--ease);
    color: var(--text);
  }
  .menu button:hover {
    background: var(--surface-hover);
  }
  .menu :global(svg) {
    color: var(--text-2);
    flex: none;
  }
  kbd {
    margin-left: auto;
    font: inherit;
    font-size: var(--fs-sm);
    color: var(--text-3);
  }
  .menu button:disabled {
    opacity: 0.45;
    cursor: default;
  }
  .menu button:disabled:hover {
    background: none;
  }
  .flyout.wide {
    width: 260px;
  }
  .flyout .rn {
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .flyout .rm {
    color: var(--text-3);
    font-size: var(--fs-sm);
  }
  .flyout .none {
    padding: var(--sp-2);
    color: var(--text-3);
  }
  .sep {
    height: 1px;
    margin: var(--sp-1) 0;
    background: var(--border);
  }
  .sub {
    position: relative;
  }
  .sub :global(.chev) {
    margin-left: auto;
  }
  .flyout {
    display: none;
    position: absolute;
    top: -9px;
    left: calc(100% + 2px);
    width: 200px;
    padding: var(--sp-2);
    background: var(--surface);
    border-radius: var(--radius-lg);
    box-shadow: var(--shadow-pop);
  }
  /* bridge the gap so the flyout stays open while moving the pointer */
  .flyout::before {
    content: '';
    position: absolute;
    left: -8px;
    top: 0;
    width: 8px;
    height: 100%;
  }
  .sub:hover .flyout,
  .sub:focus-within .flyout {
    display: block;
  }
  .sub:hover > button {
    background: var(--surface-hover);
  }
</style>
