<script lang="ts">
  import { Search, Cable, Grid3x3, ChevronRight, ChevronDown, FileCode } from '@lucide/svelte';
  import type { Component } from 'svelte';
  import { categoryIcon, registry } from '../parts/registry';
  import { TEMPLATES } from '../api';
  import { categoryLabel, orderCategories } from './paletteOrder';
  import type { Armed, CircuitStore } from '../circuit/store.svelte';

  let { store, ontemplate }: { store: CircuitStore; ontemplate?: (id: string) => void } = $props();

  let query = $state('');
  let input: HTMLInputElement;
  const isMac = typeof navigator !== 'undefined' && /Mac/i.test(navigator.platform);

  interface Item {
    kind: 'part' | 'bb' | 'wire';
    id: string;
    name: string;
    hint: string;
    /** Full component description for the hint tooltip (empty for breadboards and the wire tool). */
    description: string;
    category: string;
    icon: Component<any>;
  }

  // Real parts from component_library(); the jumper is not listed (wires become a tool).
  const items = $derived<Item[]>([
    { kind: 'wire', id: 'wire', name: 'Wire', hint: 'Dupont jumper: click two pins, or drag', description: 'Wire tool (W). Press W or Esc again to cancel.', category: 'wiring', icon: Cable },
    ...Object.values(store.defs)
      .filter((d) => !d.hidden && d.name !== 'jumper')
      .map((d) => ({
        kind: 'part' as const,
        id: d.name,
        name: d.display_name,
        hint: d.description.split('.')[0],
        description: d.description,
        category: d.category,
        icon: registry.meta(d).icon ?? categoryIcon(d.category),
      })),
    ...store.presets.map((p) => ({
      kind: 'bb' as const,
      id: p.id,
      name: p.name,
      hint: `${p.points} tie points`,
      description: '',
      category: 'breadboard',
      icon: Grid3x3,
    })),
  ]);
  const shown = $derived(
    items.filter((i) => {
      const q = query.trim().toLowerCase();
      return !q || i.name.toLowerCase().includes(q) || i.id.includes(q);
    }),
  );
  const groups = $derived(
    orderCategories(shown.map((i) => i.category)).map((c) => ({ category: c, label: categoryLabel(c), items: shown.filter((i) => i.category === c) })),
  );

  // Collapsed sections are remembered per category; a search forces every matching section open.
  const KEY = 'pinboard.palette.collapsed';
  function loadCollapsed(): string[] {
    try {
      const v = JSON.parse(localStorage.getItem(KEY) ?? '[]');
      return Array.isArray(v) ? v.filter((x) => typeof x === 'string') : [];
    } catch {
      return [];
    }
  }
  let collapsed = $state<string[]>(loadCollapsed());
  const searching = $derived(query.trim() !== '');
  const isOpen = (c: string) => searching || !collapsed.includes(c);
  function toggle(c: string) {
    collapsed = collapsed.includes(c) ? collapsed.filter((x) => x !== c) : [...collapsed, c];
    try {
      localStorage.setItem(KEY, JSON.stringify(collapsed));
    } catch {
      /* storage unavailable: the state just is not remembered */
    }
  }

  // Click arms the tool (click again or Esc to stop); press and drag onto the canvas drops one part.
  let press: { item: Item; x: number; y: number; moved: boolean } | null = null;
  function down(e: PointerEvent, item: Item) {
    if (e.button !== 0) return;
    press = { item, x: e.clientX, y: e.clientY, moved: false };
    window.addEventListener('pointermove', move);
    window.addEventListener('pointerup', up);
  }
  function move(e: PointerEvent) {
    if (!press || press.moved || Math.hypot(e.clientX - press.x, e.clientY - press.y) < 5) return;
    if (press.item.kind === 'wire') return; // the wire tool is click-to-arm only
    press.moved = true;
    store.armed = armOf(press.item);
    store.armedRot = 0;
    store.panelDrag = true;
  }
  function up() {
    window.removeEventListener('pointermove', move);
    window.removeEventListener('pointerup', up);
    if (!press) return;
    const { item, moved } = press;
    press = null;
    if (moved) {
      // released over the canvas: Canvas already placed it; released elsewhere: cancel.
      if (store.panelDrag) {
        store.panelDrag = false;
        store.armed = null;
      }
      return;
    }
    const same = isArmed(item);
    store.armed = same ? null : armOf(item);
    store.armedRot = 0;
  }
  const armOf = (i: Item): Armed => (i.kind === 'wire' ? { kind: 'wire' } : { kind: i.kind, id: i.id });
  const isArmed = (i: Item) => (i.kind === 'wire' ? store.armed?.kind === 'wire' : store.armed?.kind === i.kind && (store.armed as { id: string }).id === i.id);

  // Templates flyout: opens to the right on hover, positioned with fixed coords so the scrolling panel does not clip it.
  let tplOpen = $state(false);
  let tplPos = $state({ x: 0, y: 0 });
  let tplRow: HTMLElement;
  let closeTimer: ReturnType<typeof setTimeout>;
  function openTpl() {
    clearTimeout(closeTimer);
    const r = tplRow.getBoundingClientRect();
    tplPos = { x: r.right + 8, y: r.top };
    tplOpen = true;
  }
  function closeTpl() {
    closeTimer = setTimeout(() => (tplOpen = false), 140);
  }

  function onkey(e: KeyboardEvent) {
    if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 'k') {
      e.preventDefault();
      input.focus();
      input.select();
    }
  }
</script>

<svelte:window onkeydown={onkey} />

<aside class="panel" data-testid="components-panel">
  <h2>Components</h2>
  <label class="search">
    <Search size={15} />
    <input bind:this={input} bind:value={query} placeholder="Search" data-testid="search" />
    <kbd>{isMac ? '⌘K' : 'Ctrl+K'}</kbd>
  </label>

  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="tpl" bind:this={tplRow} onmouseenter={openTpl} onmouseleave={closeTpl} data-testid="templates-row">
    <button class="item" aria-haspopup="menu" aria-expanded={tplOpen} onfocus={openTpl}>
      <span class="ico alt"><FileCode size={17} /></span>
      <span class="txt"><b>Templates</b><small>Starter circuits and sketches</small></span>
      <ChevronRight size={16} class="chev" />
    </button>
  </div>

  {#each groups as g (g.category)}
    <section>
      <h3>
        <button class="sec" aria-expanded={isOpen(g.category)} aria-controls={`sec-${g.category}`} data-testid={`section-${g.category}`} onclick={() => toggle(g.category)}>
          <ChevronDown size={14} class={['sec-chev', !isOpen(g.category) && 'shut']} />
          <span class="sec-name">{g.label}</span>
          <span class="count" data-testid={`section-count-${g.category}`}>{g.items.length}</span>
        </button>
      </h3>
      <ul id={`sec-${g.category}`} hidden={!isOpen(g.category)}>
        {#each g.items as p (p.kind + p.id)}
          <li>
            <button
              class="item"
              class:armed={isArmed(p)}
              aria-pressed={isArmed(p)}
              {...{ 'aria-description': p.description || undefined }}
              data-testid={`part-${p.kind}-${p.id}`}
              onpointerdown={(e) => down(e, p)}
              onkeydown={(e) => {
                if (e.key === 'Enter' || e.key === ' ') {
                  e.preventDefault();
                  store.armed = isArmed(p) ? null : armOf(p);
                  store.armedRot = 0;
                }
              }}
            >
              <span class="ico"><p.icon size={17} /></span>
              <span class="txt"><b>{p.name}</b><small class="hint" title={p.description || undefined}>{p.hint}</small></span>
            </button>
          </li>
        {/each}
      </ul>
    </section>
  {:else}
    <p class="empty">No matches</p>
  {/each}
</aside>

{#if tplOpen}
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="fly" style:left="{tplPos.x}px" style:top="{tplPos.y}px" onmouseenter={openTpl} onmouseleave={closeTpl} data-testid="templates-flyout" role="menu" tabindex="-1">
    <h3>Templates</h3>
    {#each TEMPLATES as t (t.id)}
      <button class="item" role="menuitem" data-testid={`template-${t.id}`} onclick={() => { ontemplate?.(t.id); tplOpen = false; }}>
        <span class="ico alt"><FileCode size={16} /></span>
        <span class="txt"><b>{t.name}</b><small>{t.hint}</small></span>
      </button>
    {/each}
  </div>
{/if}

<style>
  .panel {
    width: 260px;
    flex: none;
    display: flex;
    flex-direction: column;
    gap: var(--sp-2);
    padding: var(--sp-4) var(--sp-3);
    background: var(--surface);
    border-right: 1px solid var(--border);
    overflow-y: auto;
  }
  h2 {
    margin: 0 4px;
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--text-3);
  }
  h3 {
    margin: 0;
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--text-3);
  }
  .fly h3 {
    margin: 2px 4px 4px;
  }
  /* Section headings stay pinned while their list scrolls. */
  section > h3 {
    position: sticky;
    top: calc(-1 * var(--sp-4));
    z-index: 1;
    padding-top: var(--sp-4);
    margin-top: calc(-1 * var(--sp-3));
    background: var(--surface);
  }
  .sec {
    display: flex;
    align-items: center;
    gap: 6px;
    width: 100%;
    height: 28px;
    padding: 0 4px;
    border-radius: var(--radius-sm);
    font: inherit;
    letter-spacing: inherit;
    text-transform: inherit;
    color: inherit;
    text-align: left;
    transition: background var(--dur) var(--ease), color var(--dur) var(--ease);
  }
  .sec:hover {
    background: var(--field);
    color: var(--text-2);
  }
  .sec-name {
    flex: none;
  }
  .count {
    font-weight: 500;
    letter-spacing: 0;
    color: var(--text-3);
  }
  :global(.sec-chev) {
    flex: none;
    transition: transform var(--dur) var(--ease);
  }
  :global(.sec-chev.shut) {
    transform: rotate(-90deg);
  }
  ul[hidden] {
    display: none;
  }
  .search {
    display: flex;
    align-items: center;
    gap: 8px;
    height: var(--ctl-h);
    padding: 0 var(--sp-2);
    background: var(--field);
    border-radius: var(--radius-md);
    color: var(--text-3);
    user-select: text;
    transition: background var(--dur) var(--ease);
  }
  .search:hover {
    background: var(--field-hover);
  }
  .search:has(input:focus-visible) {
    outline: var(--focus-w) solid var(--accent);
    outline-offset: var(--focus-gap);
  }
  input {
    flex: 1;
    min-width: 0;
    border: 0;
    outline: 0;
    background: none;
    text-align: left;
  }
  input::placeholder {
    color: var(--text-3);
  }
  kbd {
    font: inherit;
    font-size: 11px;
    font-weight: 600;
    padding: 0 5px;
    border-radius: var(--radius-sm);
    background: var(--surface);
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
  .item {
    display: flex;
    align-items: center;
    gap: var(--sp-2);
    width: 100%;
    padding: 6px var(--sp-2);
    border-radius: var(--radius-md);
    text-align: left;
    touch-action: none;
    transition: background var(--dur) var(--ease);
  }
  .item:hover {
    background: var(--field);
  }
  .item.armed {
    background: var(--accent-soft);
  }
  .ico {
    display: grid;
    place-items: center;
    flex: none;
    width: 28px;
    height: 28px;
    color: var(--accent);
  }
  .ico.alt {
    color: var(--text-2);
  }
  .txt {
    display: flex;
    flex-direction: column;
    flex: 1;
    min-width: 0;
  }
  .txt b {
    font-weight: 600;
  }
  small {
    color: var(--text-3);
    font-size: var(--fs-sm);
    line-height: 1.3;
  }
  /* Hint: at most two lines; the full description is in the title tooltip. */
  small.hint {
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    overflow: hidden;
    overflow-wrap: anywhere;
  }
  :global(.chev) {
    color: var(--text-3);
    flex: none;
  }
  .empty {
    padding: 16px;
    text-align: center;
    color: var(--text-3);
  }
  .fly {
    position: fixed;
    z-index: 30;
    width: 260px;
    padding: var(--sp-2);
    background: var(--surface);
    border-radius: var(--radius-lg);
    box-shadow: var(--shadow-pop);
  }
</style>
