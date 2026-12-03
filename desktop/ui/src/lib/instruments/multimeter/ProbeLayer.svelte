<script lang="ts">
  // SVG overlay inside the canvas (world mm): the two probe markers, the snap ring while dragging.
  // Rendered only while the multimeter is open. Markers sit on `store.endMm(end)`, so they follow
  // boards, breadboards and parts. Dragging a marker uses the same drag as a tray chip.
  import type { CircuitStore } from '../../circuit/store.svelte';
  import { startProbeDrag } from './drag';
  import { ownerOf, probes, type Which } from './probes.svelte';

  let { store, k }: { store: CircuitStore; k: number } = $props();
  const marks = $derived(
    (['plus', 'minus', 'ch1', 'ch2'] as Which[]).flatMap((w) => {
      const p = probes.get(w);
      const at = p && store.endMm(p.end);
      // The probe being dragged is drawn by the ghost, not at its old node.
      return p && at && ownerOf(w) === probes.owner && probes.drag?.which !== w ? [{ w, p, x: at[0], y: at[1] }] : [];
    }),
  );
  const hover = $derived(probes.drag?.hover ?? null);
  const LABEL: Record<Which, string> = { plus: 'Red probe', minus: 'Black probe', ch1: 'Scope CH1 probe', ch2: 'Scope CH2 probe' };
  const SIGN: Record<Which, string> = { plus: '+', minus: '−', ch1: '1', ch2: '2' };
</script>

{#if probes.active}
  <g class="probes" data-testid="probe-layer">
    {#if hover}
      <g transform="translate({hover.x} {hover.y}) scale({1 / k})" pointer-events="none">
        <circle r="11" class="ring" data-testid="probe-snap" />
        <text x="16" y="-12" class="lbl show">{hover.title}</text>
      </g>
    {/if}
    {#each marks as m (m.w)}
      <g
        class="mk {m.w}"
        transform="translate({m.x} {m.y}) scale({1 / k})"
        data-testid="probe-{m.w}"
        data-node={m.p.title}
        role="img"
        aria-label="{LABEL[m.w]} on {m.p.title}"
        onpointerdown={(e) => startProbeDrag(m.w, e)}
      >
        <title>{m.p.title}{m.p.detail ? ` (${m.p.detail})` : ''}</title>
        <circle r="13" fill="transparent" />
        <line x1="5" y1="-5" x2="30" y2="-30" class="stick-o" />
        <line x1="5" y1="-5" x2="30" y2="-30" class="stick" />
        <circle r="7" class="tip" />
        <circle cx="35" cy="-35" r="10" class="cap" />
        <text x="35" y="-35" class="sign">{SIGN[m.w]}</text>
        <text x="18" y="12" class="lbl">{m.p.title}</text>
      </g>
    {/each}
  </g>
{/if}

<style>
  .mk {
    cursor: grab;
    --pc: var(--probe-red);
  }
  .mk.minus {
    --pc: var(--probe-black);
  }
  .mk.ch1 {
    --pc: var(--scope-ch1);
  }
  .mk.ch2 {
    --pc: var(--scope-ch2);
  }
  .stick-o {
    stroke: var(--probe-ink);
    stroke-opacity: 0.85;
    stroke-width: 9;
    stroke-linecap: round;
  }
  .stick {
    stroke: var(--pc);
    stroke-width: 5;
    stroke-linecap: round;
  }
  .tip {
    fill: var(--pc);
    fill-opacity: 0.22;
    stroke: var(--pc);
    stroke-width: 2.5;
  }
  .cap {
    fill: var(--pc);
    stroke: var(--probe-ink);
    stroke-opacity: 0.85;
    stroke-width: 2;
  }
  .ch1 .sign,
  .ch2 .sign {
    fill: #101317;
  }
  .sign {
    fill: var(--probe-ink);
    font: 700 15px var(--font);
    text-anchor: middle;
    dominant-baseline: central;
    pointer-events: none;
  }
  .lbl {
    fill: var(--text);
    font: 600 12px var(--font);
    paint-order: stroke;
    stroke: var(--canvas);
    stroke-width: 4;
    stroke-linejoin: round;
    opacity: 0;
    pointer-events: none;
  }
  .mk:hover .lbl,
  .lbl.show {
    opacity: 1;
  }
  .ring {
    fill: var(--accent);
    fill-opacity: 0.2;
    stroke: var(--accent);
    stroke-width: 2.5;
  }
</style>
