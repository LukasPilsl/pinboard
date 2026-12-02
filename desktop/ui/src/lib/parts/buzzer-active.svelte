<script module lang="ts">
  import { Volume2 } from '@lucide/svelte';
  import type { PartMeta } from './types';
  export const part: PartMeta = { icon: Volume2 };
</script>

<script lang="ts">
  import type { ArtProps } from './types';
  let { pins, body, outputs }: ArtProps = $props();
  const sounding = $derived((outputs.sounding ?? 0) >= 0.5);
  let reduce = $state(typeof matchMedia === 'function' && matchMedia('(prefers-reduced-motion: reduce)').matches);
  $effect(() => {
    if (typeof matchMedia !== 'function') return;
    const mq = matchMedia('(prefers-reduced-motion: reduce)');
    const on = () => (reduce = mq.matches);
    mq.addEventListener('change', on);
    return () => mq.removeEventListener('change', on);
  });
  const animated = $derived(sounding && !reduce);

  // Top view of a 12 mm round buzzer: black can, raised rim, sound hole in the middle. Three arcs
  // on each side of the hole stand for the sound waves; they sit on the can top so the art keeps
  // the footprint box.
  const R = $derived(body.w / 2);
  const cx = $derived(body.cx);
  const arc = (r: number, a0: number, a1: number) => {
    const p = (a: number) => `${(cx + r * Math.cos((a * Math.PI) / 180)).toFixed(3)} ${(r * Math.sin((a * Math.PI) / 180)).toFixed(3)}`;
    return `M${p(a0)} A${r} ${r} 0 0 1 ${p(a1)}`;
  };
  const RADII = [2.0, 2.8, 3.6];
</script>

<circle {cx} cy="0" r={R} fill="#1d1e23" stroke="#000000aa" stroke-width="0.15" />
<circle {cx} cy="0" r={R - 0.55} fill="#26272d" stroke="#ffffff14" stroke-width="0.12" />
<path d={arc(R - 1.0, -150, -95)} fill="none" stroke="#ffffff" stroke-opacity="0.16" stroke-width="0.4" stroke-linecap="round" />
<circle {cx} cy="0" r="1.05" fill="#050506" stroke="#4a4c55" stroke-width="0.22" />
<g data-testid="buzzer-waves" data-sounding={sounding} data-animated={animated} class="waves" class:on={sounding} class:anim={animated}>
  {#each RADII as r, i}
    <path class="wave w{i}" d={arc(r, -78, -22)} />
    <path class="wave w{i}" d={arc(r, 102, 158)} />
  {/each}
</g>
<!-- polarity: + marks the plus lead (left in the local frame) -->
<text x={pins[0].x + 0.05} y="-2.35" font-size="1.9" text-anchor="middle" class="plus">+</text>

<style>
  .wave {
    fill: none;
    stroke: #ffc23d;
    stroke-width: 0.38;
    stroke-linecap: round;
    opacity: 0;
  }
  .on .wave {
    opacity: 0.95;
  }
  .anim .wave {
    animation: pb-buzz 0.9s ease-in-out infinite;
  }
  .anim .w1 {
    animation-delay: 0.15s;
  }
  .anim .w2 {
    animation-delay: 0.3s;
  }
  @keyframes pb-buzz {
    0%,
    100% {
      opacity: 0.2;
    }
    45% {
      opacity: 1;
    }
  }
  .plus {
    font-family: var(--font);
    font-weight: 800;
    fill: #f0f0f0;
    opacity: 0.92;
    pointer-events: none;
  }
  @media (prefers-reduced-motion: reduce) {
    .anim .wave {
      animation: none;
    }
  }
</style>
