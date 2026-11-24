<script lang="ts">
  // A Dupont jumper cable: a thick insulated wire made of horizontal/vertical segments, with a small black
  // squared plastic boot and a metal pin tip at each end. World units are mm (hole pitch 2.54).
  import { colorHex, endDir, type Pt } from '../../circuit/wires';
  import type { WireColorName } from '../../circuit/types';

  let {
    id,
    path,
    color,
    selected = false,
    ghost = false,
  }: { id?: string; path: Pt[]; color: WireColorName; selected?: boolean; ghost?: boolean } = $props();

  const W = 1.25; // cable thickness
  const d = $derived('M' + path.map((p) => `${p[0].toFixed(3)} ${p[1].toFixed(3)}`).join(' L'));
  const hex = $derived(colorHex(color));
  const ends = $derived(
    path.length > 1
      ? (['a', 'b'] as const).map((w) => {
          const p = w === 'a' ? path[0] : path[path.length - 1];
          const v = endDir(path, w);
          return { p, deg: (Math.atan2(v[1], v[0]) * 180) / Math.PI };
        })
      : [],
  );
</script>

<g class="wire" class:ghost data-testid={ghost ? 'wire-ghost' : 'wire'} data-id={id} data-color={color}>
  {#if selected}
    <path {d} class="halo" stroke-width={W + 1.5} />
  {/if}
  <path {d} class="shadow" stroke-width={W + 0.5} transform="translate(0.15 0.25)" />
  <path {d} class="edge" stroke-width={W + 0.28} />
  <path {d} class="body" stroke={hex} stroke-width={W} />
  <path {d} class="sheen" stroke-width={W * 0.28} transform="translate(-0.2 -0.2)" />
  {#each ends as e}
    <g transform="translate({e.p[0]} {e.p[1]}) rotate({e.deg})">
      <!-- metal pin tip: starts at the hole centre and runs into the boot -->
      <rect x="-0.1" y="-0.34" width="2.5" height="0.68" rx="0.12" class="metal" />
      <rect x="-0.1" y="-0.34" width="2.5" height="0.2" rx="0.1" class="metal-hi" />
      <!-- black squared housing -->
      <rect x="2.0" y="-1.32" width="4.4" height="2.64" rx="0.38" class="boot" />
      <rect x="2.0" y="-1.32" width="4.4" height="0.55" rx="0.3" class="boot-hi" />
      <path d="M3.3 -1.1 V1.1 M4.2 -1.1 V1.1 M5.1 -1.1 V1.1" class="ridge" />
      <!-- colour band where the cable enters the boot -->
      <rect x="6.2" y="-0.8" width="0.35" height="1.6" rx="0.1" fill={hex} class="band" />
    </g>
  {/each}
</g>

<style>
  .wire {
    pointer-events: none;
  }
  .wire.ghost {
    opacity: 0.8;
  }
  path {
    fill: none;
    stroke-linejoin: round;
    stroke-linecap: butt;
  }
  .halo {
    stroke: var(--accent);
    stroke-opacity: 0.5;
    stroke-linecap: round;
  }
  .shadow {
    stroke: #0b1220;
    stroke-opacity: 0.22;
  }
  .edge {
    stroke: #14181f;
    stroke-opacity: 0.55;
  }
  .sheen {
    stroke: #fff;
    stroke-opacity: 0.28;
  }
  .metal {
    fill: #c3c8d0;
    stroke: #7d838d;
    stroke-width: 0.06;
  }
  .metal-hi {
    fill: #f1f3f6;
    opacity: 0.8;
  }
  .boot {
    fill: #15181d;
    stroke: #05070a;
    stroke-width: 0.08;
  }
  .boot-hi {
    fill: #3a4049;
    opacity: 0.75;
  }
  .ridge {
    stroke: #343a43;
    stroke-width: 0.12;
    fill: none;
  }
  .band {
    opacity: 0.9;
  }
</style>
