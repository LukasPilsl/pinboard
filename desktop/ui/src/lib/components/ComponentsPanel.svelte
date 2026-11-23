<script lang="ts">
  import { Search, Spline, Lightbulb, Zap, ToggleLeft, CircleDot, SlidersHorizontal, Cable } from '@lucide/svelte';

  let query = $state('');
  let input: HTMLInputElement;
  const isMac = typeof navigator !== 'undefined' && /Mac/i.test(navigator.platform);

  const parts = [
    { name: 'Wire', icon: Cable, hint: 'Draw connections' },
    { name: 'LED', icon: Lightbulb, hint: 'Light emitting diode' },
    { name: 'Resistor', icon: Zap, hint: 'Fixed resistance' },
    { name: 'Push button', icon: CircleDot, hint: 'Momentary switch' },
    { name: 'Switch', icon: ToggleLeft, hint: 'Slide switch' },
    { name: 'Potentiometer', icon: SlidersHorizontal, hint: 'Variable resistor' },
    { name: 'Capacitor', icon: Spline, hint: 'Stores charge' },
  ];
  const shown = $derived(parts.filter((p) => p.name.toLowerCase().includes(query.trim().toLowerCase())));

  function onkey(e: KeyboardEvent) {
    if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 'k') {
      e.preventDefault();
      input.focus();
      input.select();
    }
  }
</script>

<svelte:window onkeydown={onkey} />

<aside class="panel">
  <h2>Components</h2>
  <label class="search">
    <Search size={15} />
    <input bind:this={input} bind:value={query} placeholder="Search" data-testid="search" />
    <kbd>{isMac ? '⌘K' : 'Ctrl+K'}</kbd>
  </label>
  <ul>
    {#each shown as p (p.name)}
      <li>
        <button class="item">
          <span class="ico"><p.icon size={17} /></span>
          <span class="txt"><b>{p.name}</b><small>{p.hint}</small></span>
        </button>
      </li>
    {:else}
      <li class="empty">No matches</li>
    {/each}
  </ul>
</aside>

<style>
  .panel {
    width: 268px;
    flex: none;
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: 16px 12px;
    background: var(--surface);
    border-right: 1px solid var(--border);
    overflow-y: auto;
  }
  h2 {
    margin: 0 4px;
    font-size: 11px;
    font-weight: 650;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--text-3);
  }
  .search {
    display: flex;
    align-items: center;
    gap: 8px;
    height: 38px;
    padding: 0 12px;
    background: var(--surface-2);
    border: 1px solid transparent;
    border-radius: var(--radius-pill);
    color: var(--text-3);
    transition: border-color 0.15s var(--ease), background 0.15s var(--ease), box-shadow 0.15s var(--ease);
    user-select: text;
  }
  .search:focus-within {
    background: var(--surface);
    border-color: var(--accent);
    box-shadow: 0 0 0 3px var(--accent-soft);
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
    padding: 2px 7px;
    border-radius: 6px;
    background: var(--surface);
    border: 1px solid var(--border);
    color: var(--text-3);
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .item {
    display: flex;
    align-items: center;
    gap: 12px;
    width: 100%;
    padding: 8px;
    border-radius: var(--radius-md);
    text-align: left;
    transition: background 0.15s var(--ease), transform 0.15s var(--ease);
  }
  .item:hover {
    background: var(--surface-hover);
    transform: translateX(2px);
  }
  .ico {
    display: grid;
    place-items: center;
    width: 36px;
    height: 36px;
    border-radius: 10px;
    background: var(--accent-soft);
    color: var(--accent);
  }
  .txt {
    display: flex;
    flex-direction: column;
  }
  small {
    color: var(--text-3);
    font-size: 11.5px;
  }
  .empty {
    padding: 16px;
    text-align: center;
    color: var(--text-3);
  }
</style>
