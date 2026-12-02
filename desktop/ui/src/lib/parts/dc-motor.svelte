<script module lang="ts">
  import { Fan } from '@lucide/svelte';
  import type { PartMeta } from './types';
  // The can hangs below the terminal row: its top edge sits 1 mm above the pins.
  export const part: PartMeta = { icon: Fan, body: { anchor: 'below', margin: 1 } };
</script>

<script lang="ts">
  import type { ArtProps } from './types';
  let { pins, body, outputs }: ArtProps = $props();
  const speed = $derived(outputs.speed ?? 0);
  const running = $derived(Math.abs(speed) > 0.02);
  let reduce = $state(typeof matchMedia === 'function' && matchMedia('(prefers-reduced-motion: reduce)').matches);
  let angle = $state(0);
  const spinning = $derived(running && !reduce);

  $effect(() => {
    if (typeof matchMedia !== 'function') return;
    const mq = matchMedia('(prefers-reduced-motion: reduce)');
    const on = () => (reduce = mq.matches);
    mq.addEventListener('change', on);
    return () => mq.removeEventListener('change', on);
  });
  // Angle advances in proportion to the speed output: full speed is 2 turns per second on screen
  // (the real shaft is far too fast to read). Stopped at 0.
  $effect(() => {
    if (!spinning) return;
    let raf = 0;
    let last = 0;
    const step = (t: number) => {
      const dt = last ? Math.min(t - last, 100) : 0;
      last = t;
      angle = (angle + speed * 720 * (dt / 1000)) % 360;
      raf = requestAnimationFrame(step);
    };
    raf = requestAnimationFrame(step);
    return () => cancelAnimationFrame(raf);
  });

  const bx0 = $derived(body.cx - body.w / 2);
  const by0 = $derived(body.cy - body.h / 2);
  const cx = $derived(body.cx);
  const cy = $derived(body.cy + 1.4);
  // Three-blade rotor: each blade is a rounded petal from the hub outwards.
  const BLADES = [0, 120, 240];
</script>

<!-- can: end view of a 130-size hobby motor (flat sides), metal -->
<rect x={bx0} y={by0} width={body.w} height={body.h} rx="3.4" fill="#aab0bb" stroke="#00000066" stroke-width="0.15" />
<rect x={bx0 + 0.9} y={by0 + 0.9} width={body.w - 1.8} height={body.h - 1.8} rx="2.7" fill="#c3c8d1" />
<rect x={bx0 + 1.1} y={by0 + 3.2} width="1.1" height={body.h - 6.4} rx="0.55" fill="#ffffff" opacity="0.45" />
<!-- terminals: brass tabs at the top end, under the pin dots -->
{#each pins as p}
  <rect x={p.x - 0.8} y={by0} width="1.6" height={p.y - by0 + 1.2} rx="0.3" fill="#d1a447" stroke="#00000055" stroke-width="0.12" />
{/each}
<!-- end cap with the shaft boss -->
<circle {cx} {cy} r="6.1" fill="#8c929e" stroke="#00000055" stroke-width="0.15" />
<circle {cx} {cy} r="5.3" fill="#2a2c33" />
{#if running}
  <circle {cx} {cy} r="5.0" fill="#e9edf5" opacity={Math.min(0.5, Math.abs(speed) * 0.5)} data-testid="motor-blur" />
{/if}
<g
  data-testid="motor-rotor"
  data-running={running}
  data-spinning={spinning}
  data-speed={speed.toFixed(2)}
  data-angle={angle.toFixed(1)}
  transform={`rotate(${angle} ${cx} ${cy})`}
>
  {#each BLADES as a}
    <path d={`M${cx - 0.9} ${cy - 0.8} C${cx - 2.6} ${cy - 3.2} ${cx - 1.6} ${cy - 4.9} ${cx} ${cy - 4.9} C${cx + 1.6} ${cy - 4.9} ${cx + 2.4} ${cy - 3.0} ${cx + 0.9} ${cy - 0.8} Z`} fill="#e24b4b" stroke="#00000044" stroke-width="0.12" transform={`rotate(${a} ${cx} ${cy})`} />
  {/each}
  <circle {cx} {cy} r="1.15" fill="#d9dde4" stroke="#00000066" stroke-width="0.15" />
  <circle {cx} {cy} r="0.4" fill="#5b6070" />
</g>
