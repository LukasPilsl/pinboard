<script lang="ts">
  // DC voltmeter panel: a steady readout and two probe chips to drag onto the canvas.
  // Reads V(+) - V(-) from `sim.snap.probe_voltages`; shows nothing until both probes sit on nodes.
  import { onDestroy, onMount } from 'svelte';
  import { X } from '@lucide/svelte';
  import type { CircuitStore } from '../../circuit/store.svelte';
  import { sim } from '../../sim/sim.svelte';
  import { startProbeDrag } from './drag';
  import { formatVolts } from './format';
  import { reading } from './measure';
  import { probes, type Which } from './probes.svelte';

  let { store }: { store: CircuitStore } = $props();
  let root: HTMLElement;

  onMount(() => {
    probes.panelRect = () => document.querySelector('[data-testid="instrument-flyout"]')?.getBoundingClientRect() ?? root?.getBoundingClientRect() ?? null;
  });
  onDestroy(() => (probes.panelRect = null));

  // A probe whose part or hole is gone (deleted, board swapped) counts as not placed.
  const placed = (w: Which) => {
    const p = probes.get(w);
    return p && store.endMm(p.end) ? p : null;
  };
  const plus = $derived(placed('plus'));
  const minus = $derived(placed('minus'));
  const r = $derived(reading(plus?.end ?? null, minus?.end ?? null, sim.snap?.probe_voltages, sim.loaded));
  const t = $derived(r.state === 'value' ? formatVolts(r.volts) : null);
  const note = $derived(
    r.state === 'prompt'
      ? 'Place both probes'
      : r.state === 'open'
        ? 'Open: floating net'
        : r.state === 'wait'
          ? r.why === 'no-sim'
            ? 'No simulation loaded'
            : 'Waiting for the simulation'
          : `${plus?.title} − ${minus?.title}`,
  );
  const chips: { w: Which; name: string; sign: string }[] = [
    { w: 'plus', name: 'Red probe (+)', sign: '+' },
    { w: 'minus', name: 'Black probe (−)', sign: '−' },
  ];
  const anyPlaced = $derived(!!probes.plus || !!probes.minus);
</script>

<div class="mm" bind:this={root} data-testid="multimeter">
  <div class="lcd" role="status" aria-live="off" aria-label="DC voltage reading" data-testid="mm-readout" data-state={r.state}>
    <div class="digits">
      {#if t}
        <span class="sign" data-testid="mm-sign">{t.sign}</span>
        <span class="num" data-testid="mm-value">{t.num}</span>
        <span class="unit" data-testid="mm-unit">{t.unit}</span>
      {:else}
        <span class="sign"></span>
        <span class="num dash" data-testid="mm-value">{r.state === 'prompt' ? '— —' : r.state === 'open' ? 'open' : '—'}</span>
        <span class="unit"></span>
      {/if}
    </div>
    <div class="sub" data-testid="mm-note">{note}</div>
    <div class="mode">V <span>DC</span></div>
  </div>

  <ul class="chips">
    {#each chips as c (c.w)}
      {@const p = probes.get(c.w)}
      {@const ok = placed(c.w)}
      <li class="row">
        <button
          class="chip {c.w}"
          class:out={!!ok}
          title="Drag onto a pin, hole or wire end"
          aria-label="{c.name}: drag onto the canvas"
          data-testid="chip-{c.w}"
          onpointerdown={(e) => startProbeDrag(c.w, e)}
        >
          <i>{c.sign}</i>
        </button>
        <span class="where" data-testid="chip-{c.w}-node">{p ? (ok ? p.title : `${p.title} (missing)`) : 'In tray'}</span>
        {#if p}
          <button class="rm" title="Remove probe" aria-label="Remove {c.name}" data-testid="remove-{c.w}" onclick={() => probes.remove(c.w)}>
            <X size={14} strokeWidth={1.75} />
          </button>
        {/if}
      </li>
    {/each}
  </ul>
  <p class="hint">Drag a probe onto any pin, hole or wire end. Drag it back here to remove it.</p>
  {#if anyPlaced}
    <button class="clear" data-testid="mm-clear" onclick={() => probes.clear()}>Clear probes</button>
  {/if}
</div>

{#if probes.drag}
  <div class="ghost {probes.drag.which}" style:left="{probes.drag.x}px" style:top="{probes.drag.y}px" data-testid="probe-ghost"><i>{probes.drag.which === 'plus' ? '+' : '−'}</i></div>
{/if}

<style>
  .mm {
    display: flex;
    flex-direction: column;
    gap: var(--sp-3);
  }
  .lcd {
    position: relative;
    padding: var(--sp-3);
    background: var(--surface-sunken);
    border-radius: var(--radius-md);
  }
  .digits {
    display: flex;
    align-items: baseline;
    justify-content: flex-end;
    gap: 4px;
    height: 40px;
    font-family: var(--font-mono);
    font-variant-numeric: tabular-nums;
    color: var(--text);
  }
  .sign {
    width: 0.6em;
    font-size: 28px;
    text-align: right;
    color: var(--text-2);
  }
  .num {
    min-width: 5.4ch;
    font-size: 30px;
    font-weight: 600;
    text-align: right;
    letter-spacing: 0;
  }
  .num.dash {
    color: var(--text-3);
    font-size: 24px;
  }
  .unit {
    width: 2.2ch;
    font-size: 16px;
    color: var(--text-2);
  }
  .sub {
    margin-top: var(--sp-1);
    height: 16px;
    font-size: var(--fs-sm);
    color: var(--text-2);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .mode {
    position: absolute;
    left: var(--sp-3);
    top: var(--sp-2);
    font-size: var(--fs-xs);
    font-weight: 600;
    color: var(--text-3);
  }
  .mode span {
    font-weight: 500;
  }
  .chips {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: var(--sp-2);
  }
  .row {
    display: flex;
    align-items: center;
    gap: var(--sp-2);
    height: 28px;
  }
  .chip,
  .ghost {
    --pc: var(--probe-red);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    flex: none;
    width: 44px;
    height: 24px;
    border-radius: var(--radius-pill);
    background: var(--pc);
    color: var(--probe-ink);
    touch-action: none;
  }
  .chip.minus,
  .ghost.minus {
    --pc: var(--probe-black);
  }
  .chip {
    cursor: grab;
    position: relative;
    box-shadow: 0 0 0 1px var(--text-3);
  }
  /* placed: full-strength colour (text stays white on it), with a small success dot as the state cue */
  .chip.out::after {
    content: '';
    position: absolute;
    top: -3px;
    right: -3px;
    width: 9px;
    height: 9px;
    border-radius: 50%;
    background: var(--success);
    box-shadow: 0 0 0 2px var(--surface);
  }
  .chip i,
  .ghost i {
    font-style: normal;
    font-weight: 700;
    font-size: 15px;
    line-height: 1;
  }
  .ghost {
    position: fixed;
    z-index: 100;
    transform: translate(-50%, -50%);
    pointer-events: none;
    box-shadow: var(--shadow-pop);
  }
  .where {
    flex: 1;
    min-width: 0;
    font-size: var(--fs-md);
    color: var(--text);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .rm {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 24px;
    height: 24px;
    border-radius: var(--radius-sm);
    color: var(--text-2);
  }
  .rm:hover {
    background: var(--field-hover);
    color: var(--text);
  }
  .hint {
    margin: 0;
    font-size: var(--fs-sm);
    color: var(--text-3);
  }
  .clear {
    align-self: flex-start;
    height: var(--ctl-h);
    padding: 0 var(--sp-3);
    border-radius: var(--radius-md);
    background: var(--field);
    color: var(--text-2);
    font-size: var(--fs-md);
    transition: background var(--dur) var(--ease);
  }
  .clear:hover {
    background: var(--field-hover);
    color: var(--text);
  }
</style>
