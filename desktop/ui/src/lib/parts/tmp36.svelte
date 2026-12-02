<script module lang="ts">
  import { Thermometer } from '@lucide/svelte';
  import type { PartMeta } from './types';
  const T_MIN = -40;
  const T_MAX = 125;
  /** Input 0..1 to degrees C (same mapping as core/src/circuit/parts/tmp36.rs). */
  const celsius = (v: number) => T_MIN + (T_MAX - T_MIN) * v;
  export const part: PartMeta = {
    icon: Thermometer,
    inputs: [
      {
        name: 'temperature',
        label: 'Temperature',
        min: 0,
        max: 1,
        default: (25 - T_MIN) / (T_MAX - T_MIN),
        gesture: 'drag-linear',
        step: 0.005,
        // Grab: the package and the slider under it; the body corners still move the part.
        grab: { r: 2.3 },
        format: (v) => `${celsius(v).toFixed(1)} °C (${(0.5 + celsius(v) / 100).toFixed(2)} V)`,
      },
    ],
  };
</script>

<script lang="ts">
  import type { ArtProps } from './types';
  let { pins, body, inputs }: ArtProps = $props();
  const C = { backing: '#8a93a3', pkg: '#262b33', pkgHi: '#3a414d', leg: '#cfd4dc', text: '#e6e9ee', track: '#1c2027' };
  const v = $derived(Math.min(1, Math.max(0, inputs.temperature ?? (25 + 40) / 165)));
  const t = $derived(celsius(v));
  const bx0 = $derived(body.cx - body.w / 2);
  const by0 = $derived(body.cy - body.h / 2);
  const tx0 = $derived(body.cx - 1.6);
  const tw = 3.2;
  const ty = $derived(body.cy + 1.55);
  const kx = $derived(tx0 + tw * v);
  const knobFill = $derived(`hsl(${Math.round(215 - 215 * v)} 75% 55%)`);
</script>

<rect x={bx0} y={by0} width={body.w} height={body.h} rx="0.8" fill={C.backing} opacity="0.22" stroke="#00000033" stroke-width="0.12" />
<!-- legs from the flat face to the pins -->
{#each pins as p}
  <line x1={p.x} y1={body.cy - 0.55} x2={p.x} y2={p.y} stroke={C.leg} stroke-width="0.5" />
{/each}
<!-- TO-92: half-round black package, flat face towards the legs -->
<path d={`M ${body.cx - 3.2} ${body.cy - 0.55} A 3.2 2.0 0 0 1 ${body.cx + 3.2} ${body.cy - 0.55} Z`} fill={C.pkg} stroke="#00000099" stroke-width="0.15" stroke-linejoin="round" />
<path d={`M ${body.cx - 2.7} ${body.cy - 0.9} A 2.75 1.55 0 0 1 ${body.cx + 2.7} ${body.cy - 0.9}`} fill="none" stroke={C.pkgHi} stroke-width="0.3" stroke-linecap="round" opacity="0.9" />
<text x={body.cx} y={body.cy - 1.0} font-size="0.95" text-anchor="middle" fill={C.text} font-weight="600" data-testid="tmp36-temp">{t.toFixed(0)}&#176;C</text>
<!-- temperature slider -->
<rect x={tx0 - 0.3} y={ty - 0.3} width={tw + 0.6} height="0.6" rx="0.3" fill={C.track} stroke="#ffffff22" stroke-width="0.08" />
<rect x={tx0 - 0.3} y={ty - 0.3} width={tw * v + 0.3} height="0.6" rx="0.3" fill={knobFill} opacity="0.85" />
<circle cx={kx} cy={ty} r="0.62" fill={knobFill} stroke="#000000aa" stroke-width="0.15" data-testid="tmp36-knob" data-temp={t.toFixed(1)} />
<circle cx={kx - 0.18} cy={ty - 0.2} r="0.2" fill="#fff" opacity="0.5" />
