<script lang="ts">
  import { ChevronDown, ChevronRight, FilePlus, FolderOpen, Save, LayoutTemplate, BookOpen, Cpu, Home } from '@lucide/svelte';
  import Logo from './Logo.svelte';

  let { onhome }: { onhome: () => void } = $props();
  let open = $state(false);
  let root: HTMLElement;

  const templates = ['Blink LED', 'Button + LED', 'Potentiometer dimmer', 'Serial hello'];

  function onwindow(e: MouseEvent) {
    if (open && !root.contains(e.target as Node)) open = false;
  }
  function onkey(e: KeyboardEvent) {
    if (e.key === 'Escape') open = false;
  }
  function pick(fn?: () => void) {
    open = false;
    fn?.();
  }
</script>

<svelte:window onclick={onwindow} onkeydown={onkey} />

<div class="wrap" bind:this={root}>
  <button class="trigger" class:open data-testid="menu-button" aria-haspopup="menu" aria-expanded={open} onclick={() => (open = !open)}>
    <Logo />
    <ChevronDown size={14} />
  </button>

  {#if open}
    <div class="menu" role="menu">
      <button role="menuitem" onclick={() => pick()}><FilePlus size={16} />New project</button>
      <button role="menuitem" onclick={() => pick()}><FolderOpen size={16} />Open</button>
      <button role="menuitem" onclick={() => pick()}><Save size={16} />Save</button>
      <div class="sep"></div>
      <div class="sub">
        <button role="menuitem" aria-haspopup="menu"><LayoutTemplate size={16} />Templates<ChevronRight size={14} class="chev" /></button>
        <div class="flyout" role="menu">
          {#each templates as t}
            <button role="menuitem" onclick={() => pick()}>{t}</button>
          {/each}
        </div>
      </div>
      <button role="menuitem" onclick={() => pick()}><BookOpen size={16} />Examples</button>
      <button role="menuitem" onclick={() => pick()}><Cpu size={16} />Load hex…</button>
      <div class="sep"></div>
      <button role="menuitem" onclick={() => pick(onhome)}><Home size={16} />Back to start screen</button>
    </div>
  {/if}
</div>

<style>
  .wrap {
    position: relative;
  }
  .trigger {
    display: flex;
    align-items: center;
    gap: 6px;
    height: 36px;
    padding: 0 10px 0 7px;
    border-radius: var(--radius-sm);
    color: var(--text-3);
    transition: background 0.15s var(--ease);
  }
  .trigger:hover,
  .trigger.open {
    background: var(--surface-hover);
  }
  .menu {
    position: absolute;
    top: calc(100% + 8px);
    left: 0;
    width: 232px;
    padding: 6px;
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    box-shadow: var(--shadow-lg);
    z-index: 50;
    animation: pop 0.14s var(--ease);
  }
  .menu button {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    height: 34px;
    padding: 0 10px;
    border-radius: 8px;
    text-align: left;
    color: var(--text);
  }
  .menu button:hover {
    background: var(--accent-soft);
  }
  .menu :global(svg) {
    color: var(--text-2);
    flex: none;
  }
  .sep {
    height: 1px;
    margin: 6px 4px;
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
    top: -6px;
    left: calc(100% + 2px);
    width: 200px;
    padding: 6px;
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    box-shadow: var(--shadow-lg);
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
    animation: pop 0.14s var(--ease);
  }
  .sub:hover > button {
    background: var(--accent-soft);
  }
</style>
