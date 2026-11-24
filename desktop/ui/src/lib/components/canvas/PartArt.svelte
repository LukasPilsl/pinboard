<script lang="ts">
  // Part art in the footprint frame (mm, pin 0 at the origin), rotated by quarter turns.
  // Built from component.toml data only: pin positions, footprint and behavior defaults.
  import { resistorBands } from '../../circuit/geometry';
  import type { ComponentDef } from '../../circuit/types';
  import { PART_FILL } from './artStyle';

  interface Props {
    def: ComponentDef;
    origin: [number, number];
    turns: number;
    props?: { resistance_ohm?: number; color?: string };
    lit?: boolean;
    /** Eased LED brightness 0..1 from the simulation; overrides `lit` when given. */
    brightness?: number;
    pressed?: boolean;
    /** Potentiometer wiper position 0..1. */
    knob?: number;
    state?: 'ok' | 'warn' | 'bad' | null; // ghost tint
    id?: string;
    hotPin?: string | null;
  }
  let { def, origin, turns, props = {}, lit: litIn = false, brightness, pressed = false, knob = 0.5, state = null, id, hotPin = null }: Props = $props();
  const level = $derived(brightness ?? (litIn ? 1 : 0));
  const lit = $derived(level > 0.05);

  const p0 = $derived(def.pins[0]);
  const pins = $derived(def.pins.map((p) => ({ name: p.name, x: p.x_mm - p0.x_mm, y: p.y_mm - p0.y_mm })));
  const kind = $derived(def.behavior.type as string);
  const cx = $derived(pins.reduce((a, p) => a + p.x, 0) / pins.length);
  const cy = $derived(pins.reduce((a, p) => a + p.y, 0) / pins.length);
  const mid = $derived({
    x: (Math.min(...pins.map((p) => p.x)) + Math.max(...pins.map((p) => p.x))) / 2,
    y: (Math.min(...pins.map((p) => p.y)) + Math.max(...pins.map((p) => p.y))) / 2,
  });

  const LED: Record<string, string> = { red: PART_FILL.led_red, green: PART_FILL.led_green, yellow: PART_FILL.led_yellow, blue: '#3d7bf0', white: '#f4f4ee' };
  const ledColor = $derived(LED[props.color ?? (def.behavior.color as string) ?? 'red'] ?? PART_FILL.led_red);
  const ohms = $derived(props.resistance_ohm ?? (def.behavior.resistance_ohm as number) ?? 220);
  const bands = $derived(resistorBands(ohms));
  const BAND: Record<string, string> = {
    black: '#1c1d22', brown: '#7a4a21', red: '#d63a2f', orange: '#f08a24', yellow: '#f2c230', green: '#2e9e5b',
    blue: '#3a6fd8', violet: '#8a4fc7', grey: '#8d93a0', white: '#f4f4f4', gold: '#d2a93a', silver: '#c8ccd3',
  };
  const tint = $derived(state === 'bad' ? '#e5484d' : state === 'warn' ? '#e8a23a' : state === 'ok' ? '#3dc47e' : null);

  // LED dome with a flat on the cathode side (right of centre in the local frame).
  const R = 2.5;
  const FLAT = 2.3;
  const fy = Math.sqrt(R * R - FLAT * FLAT);
  const dome = $derived(`M${mid.x + FLAT} ${-fy} A${R} ${R} 0 1 0 ${mid.x + FLAT} ${fy} Z`);
</script>

<g
  class="part"
  data-testid={state ? 'part-ghost' : 'part'}
  data-part={id}
  data-component={def.name}
  data-lit={lit}
  data-level={level.toFixed(2)}
  data-pressed={pressed}
  opacity={state ? 0.78 : 1}
  transform={`translate(${origin[0]} ${origin[1]}) rotate(${turns * 90})`}
>
  {#if kind === 'led'}
    {#if lit}
      <defs>
        <radialGradient id="part-glow-{id}">
          <stop offset="0" stop-color={ledColor} stop-opacity="0.65" />
          <stop offset="0.35" stop-color={ledColor} stop-opacity="0.35" />
          <stop offset="0.7" stop-color={ledColor} stop-opacity="0.1" />
          <stop offset="1" stop-color={ledColor} stop-opacity="0" />
        </radialGradient>
      </defs>
      <circle cx={mid.x} cy="0" r="6.2" fill="url(#part-glow-{id})" opacity={level} />
    {/if}
    <path d={dome} fill={ledColor} opacity={0.86 + 0.14 * level} stroke="#00000044" stroke-width="0.18" />
    <circle cx={mid.x - 0.1} cy="0" r="1.55" fill="#ffffff" opacity={0.2 + 0.35 * level} />
    <ellipse cx={mid.x - 0.85} cy="-1.0" rx="0.85" ry="0.45" fill="#ffffff" opacity="0.6" transform={`rotate(-30 ${mid.x - 0.85} -1)`} />
    <!-- polarity: anode (+) dot, cathode flat -->
    <text x={pins[0].x - 0.1} y="-1.9" font-size="1.1" text-anchor="middle" class="plus">+</text>
  {:else if kind === 'resistor'}
    {@const x0 = pins[0].x}
    {@const x1 = pins[1].x}
    <line x1={x0} y1="0" x2={x1} y2="0" stroke="#b9bfca" stroke-width="0.5" stroke-linecap="round" />
    <rect x={x0 + 2.3} y="-1.15" width={x1 - x0 - 4.6} height="2.3" rx="1" fill="#e0cfae" stroke="#00000033" stroke-width="0.15" />
    <rect x={x0 + 2.3} y="-0.95" width={x1 - x0 - 4.6} height="0.7" rx="0.35" fill="#ffffff" opacity="0.28" />
    {#if bands}
      {#each [0, 1, 2] as i}
        <rect x={x0 + 3.5 + i * 0.95} y="-1.15" width="0.5" height="2.3" fill={BAND[bands[i]]} />
      {/each}
      <rect x={x1 - 3.5 - 0.4} y="-1.15" width="0.5" height="2.3" fill={BAND.gold} />
    {/if}
  {:else if kind === 'pushbutton'}
    <rect x={mid.x - 3} y={mid.y - 3.2} width="6" height="6.4" rx="0.7" fill={PART_FILL.chip_black} stroke="#00000066" stroke-width="0.15" />
    <!-- side legs -->
    {#each pins as p}
      <rect x={p.x < mid.x ? mid.x - 3.55 : mid.x + 2.65} y={p.y - 0.45} width="0.9" height="0.9" rx="0.15" fill="#cfd4dc" />
    {/each}
    <circle cx={mid.x} cy={mid.y} r={pressed ? 1.8 : 2.05} fill="#3a404c" stroke="#00000055" stroke-width="0.15" />
    <circle cx={mid.x - 0.2} cy={mid.y - 0.25} r={pressed ? 1.15 : 1.35} fill={pressed ? '#e8a23a' : '#566073'} />
    <circle cx={mid.x - 0.6} cy={mid.y - 0.7} r="0.5" fill="#ffffff" opacity="0.35" />
  {:else if kind === 'potentiometer'}
    {@const ang = -135 + 270 * knob}
    <rect x={mid.x - 4.5} y={mid.y - 0.9} width="9" height="8.2" rx="0.8" fill="#2f6fb5" stroke="#00000066" stroke-width="0.15" />
    <circle cx={mid.x} cy={mid.y + 3.2} r="3.3" fill="#d9dde4" stroke="#00000066" stroke-width="0.18" />
    <circle cx={mid.x} cy={mid.y + 3.2} r="2.5" fill="#b4bac6" />
    <g transform={`rotate(${ang} ${mid.x} ${mid.y + 3.2})`} data-testid="pot-knob" data-knob={knob.toFixed(2)}>
      <line x1={mid.x} y1={mid.y + 3.2} x2={mid.x} y2={mid.y + 0.9} stroke="#1c1d22" stroke-width="0.6" stroke-linecap="round" />
    </g>
  {:else}
    <rect x={mid.x - def.footprint.width_mm / 2} y={mid.y - def.footprint.height_mm / 2} width={def.footprint.width_mm} height={def.footprint.height_mm} rx="0.6" fill="#8d93a3" opacity="0.8" />
  {/if}

  <!-- legs: metal dots at every pin -->
  {#each pins as p}
    <circle cx={p.x} cy={p.y} r="0.62" fill="#d9dde4" stroke="#00000066" stroke-width="0.14" />
    {#if hotPin === p.name}
      <circle cx={p.x} cy={p.y} r="1.35" fill="none" stroke="var(--accent)" stroke-width="0.3" />
    {/if}
  {/each}
  {#if tint}
    <rect x={mid.x - def.footprint.width_mm / 2 - 0.3} y={mid.y - def.footprint.height_mm / 2 - 0.3} width={def.footprint.width_mm + 0.6} height={def.footprint.height_mm + 0.6} rx="0.9" fill="none" stroke={tint} stroke-width="0.3" stroke-dasharray="0.8 0.5" />
  {/if}
</g>

<style>
  .plus {
    font-family: var(--font);
    font-weight: 800;
    fill: #ffffff;
    opacity: 0.9;
    pointer-events: none;
  }
</style>
