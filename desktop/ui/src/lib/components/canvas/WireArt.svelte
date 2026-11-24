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
  // The cable starts where the boot ends, so the pin and boot sit on bare background rather than on the cable.
  const TRIM = 7.3;
  const cable = $derived.by(() => {
    const pts = path.map((p) => [...p] as Pt);
    const n = pts.length;
    if (n < 2) return pts;
    const cut = (i: number, j: number) => {
      const l = Math.hypot(pts[j][0] - pts[i][0], pts[j][1] - pts[i][1]);
      const t = Math.min(TRIM, l * 0.45) / (l || 1);
      pts[i] = [pts[i][0] + (pts[j][0] - pts[i][0]) * t, pts[i][1] + (pts[j][1] - pts[i][1]) * t];
    };
    cut(0, 1);
    cut(n - 1, n - 2);
    return pts;
  });
  const d = $derived('M' + cable.map((p) => `${p[0].toFixed(3)} ${p[1].toFixed(3)}`).join(' L'));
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
      <!-- square male header pin (0.64 mm): tip exactly at the hole / pin centre, running into the boot -->
      <rect x="0" y="-0.32" width="3.4" height="0.64" rx="0.04" class="metal" />
      <rect x="0.05" y="-0.27" width="3.3" height="0.16" class="metal-hi" />
      <rect x="0.05" y="0.12" width="3.3" height="0.15" class="metal-lo" />
      <rect x="0" y="-0.32" width="0.4" height="0.64" rx="0.04" class="metal-tip" />
      <!-- black squared housing -->
      <rect x="3.0" y="-1.32" width="4.4" height="2.64" rx="0.38" class="boot" />
      <rect x="3.0" y="-1.32" width="4.4" height="0.55" rx="0.3" class="boot-hi" />
      <path d="M4.3 -1.1 V1.1 M5.2 -1.1 V1.1 M6.1 -1.1 V1.1" class="ridge" />
      <!-- colour band where the cable enters the boot -->
      <rect x="7.15" y="-0.8" width="0.35" height="1.6" rx="0.1" fill={hex} class="band" />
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
    fill: #cdd2d9;
    stroke: #8a909a;
    stroke-width: 0.04;
  }
  .metal-hi {
    fill: #ffffff;
    opacity: 0.85;
  }
  .metal-lo {
    fill: #8d939d;
    opacity: 0.6;
  }
  .metal-tip {
    fill: #7b818b;
    opacity: 0.75;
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
