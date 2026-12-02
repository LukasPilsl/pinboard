<script lang="ts">
  // Part art in the footprint frame (mm, pin 0 at the origin), rotated by quarter turns.
  // Built from component.toml data only: pin positions, footprint and behavior defaults.
  // The drawn body is exactly the hit box (partBody.ts); glow, ghost tint and hot-pin ring are
  // decoration outside the `part-art` group.
  import { resistorBands } from '../../circuit/geometry';
  import type { ComponentDef } from '../../circuit/types';
  import { PART_FILL } from './artStyle';
  import { PIN_DOT_R, POT_KNOB_R, localBody } from './partBody';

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

  // Body box in the local frame; the same box is the hit region (partBody.ts, geometry.partGeom).
  const body = $derived(localBody(def));
  const bx0 = $derived(body.cx - body.w / 2);
  const by0 = $derived(body.cy - body.h / 2);

  const LED: Record<string, string> = { red: PART_FILL.led_red, green: PART_FILL.led_green, yellow: PART_FILL.led_yellow, blue: '#3d7bf0', white: '#f4f4ee' };
  const ledColor = $derived(LED[props.color ?? (def.behavior.color as string) ?? 'red'] ?? PART_FILL.led_red);
  const ohms = $derived(props.resistance_ohm ?? (def.behavior.resistance_ohm as number) ?? 220);
  const bands = $derived(resistorBands(ohms));
  const BAND: Record<string, string> = {
    black: '#1c1d22', brown: '#7a4a21', red: '#d63a2f', orange: '#f08a24', yellow: '#f2c230', green: '#2e9e5b',
    blue: '#3a6fd8', violet: '#8a4fc7', grey: '#8d93a0', white: '#f4f4f4', gold: '#d2a93a', silver: '#c8ccd3',
  };
  const tint = $derived(state === 'bad' ? '#e5484d' : state === 'warn' ? '#e8a23a' : state === 'ok' ? '#3dc47e' : null);

  // LED dome (radius = half the footprint) with a flat rim on the cathode side (right in the local frame).
  const FLAT = 2.0;
  const dome = $derived.by(() => {
    const R = body.w / 2;
    const fy = Math.sqrt(R * R - FLAT * FLAT);
    return `M${body.cx + FLAT} ${-fy} A${R} ${R} 0 1 0 ${body.cx + FLAT} ${fy} Z`;
  });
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
  {#if kind === 'led' && lit}
    <defs>
      <radialGradient id="part-glow-{id}">
        <stop offset="0" stop-color={ledColor} stop-opacity="0.65" />
        <stop offset="0.35" stop-color={ledColor} stop-opacity="0.35" />
        <stop offset="0.7" stop-color={ledColor} stop-opacity="0.1" />
        <stop offset="1" stop-color={ledColor} stop-opacity="0" />
      </radialGradient>
    </defs>
    <circle cx={body.cx} cy="0" r="6.2" fill="url(#part-glow-{id})" opacity={level} />
  {/if}

  <g data-testid="part-art">
    {#if kind === 'led'}
      <path d={dome} fill={ledColor} opacity={0.86 + 0.14 * level} stroke="#00000044" stroke-width="0.18" />
      <rect x={body.cx + FLAT} y={by0} width={body.w / 2 - FLAT} height={body.h} rx="0.1" fill={ledColor} opacity="0.7" stroke="#00000044" stroke-width="0.12" />
      <circle cx={body.cx - 0.1} cy="0" r="1.55" fill="#ffffff" opacity={0.2 + 0.35 * level} />
      <ellipse cx={body.cx - 0.85} cy="-1.0" rx="0.85" ry="0.45" fill="#ffffff" opacity="0.6" transform={`rotate(-30 ${body.cx - 0.85} -1)`} />
      <!-- polarity: anode (+) dot, cathode flat -->
      <text x={pins[0].x - 0.1} y="-1.45" font-size="1.1" text-anchor="middle" class="plus">+</text>
    {:else if kind === 'resistor'}
      <!-- leads run to the footprint ends; the body sits between the leg dots -->
      <line x1={bx0} y1="0" x2={bx0 + body.w} y2="0" stroke="#b9bfca" stroke-width="0.5" />
      <rect x={pins[0].x + 2.3} y={by0} width={pins[1].x - pins[0].x - 4.6} height={body.h} rx="1" fill="#e0cfae" stroke="#00000033" stroke-width="0.15" />
      <rect x={pins[0].x + 2.3} y={by0 + 0.2} width={pins[1].x - pins[0].x - 4.6} height="0.7" rx="0.35" fill="#ffffff" opacity="0.28" />
      {#if bands}
        {#each [0, 1, 2] as i}
          <rect x={pins[0].x + 3.5 + i * 0.95} y={by0} width="0.5" height={body.h} fill={BAND[bands[i]]} />
        {/each}
        <rect x={pins[1].x - 3.5 - 0.4} y={by0} width="0.5" height={body.h} fill={BAND.gold} />
      {/if}
    {:else if kind === 'pushbutton'}
      <rect x={bx0} y={by0} width={body.w} height={body.h} rx="0.7" fill={PART_FILL.chip_black} stroke="#00000066" stroke-width="0.15" />
      <!-- solder pads under each leg -->
      {#each pins as p}
        <rect x={p.x - 0.5} y={p.y - 0.5} width="1" height="1" rx="0.15" fill="#cfd4dc" />
      {/each}
      <circle cx={body.cx} cy={body.cy} r={pressed ? 1.8 : 2.05} fill="#3a404c" stroke="#00000055" stroke-width="0.15" />
      <circle cx={body.cx - 0.2} cy={body.cy - 0.25} r={pressed ? 1.15 : 1.35} fill={pressed ? '#e8a23a' : '#566073'} />
      <circle cx={body.cx - 0.6} cy={body.cy - 0.7} r="0.5" fill="#ffffff" opacity="0.35" />
    {:else if kind === 'potentiometer'}
      {@const ang = -135 + 270 * knob}
      <rect x={bx0} y={by0} width={body.w} height={body.h} rx="0.8" fill="#2f6fb5" stroke="#00000066" stroke-width="0.15" />
      <circle cx={body.cx} cy={body.cy} r={POT_KNOB_R} fill="#d9dde4" stroke="#00000066" stroke-width="0.18" data-testid="pot-knob-ring" />
      <circle cx={body.cx} cy={body.cy} r={POT_KNOB_R - 0.8} fill="#b4bac6" />
      <g transform={`rotate(${ang} ${body.cx} ${body.cy})`} data-testid="pot-knob" data-knob={knob.toFixed(2)}>
        <line x1={body.cx} y1={body.cy} x2={body.cx} y2={body.cy - 2.3} stroke="#1c1d22" stroke-width="0.6" stroke-linecap="round" />
      </g>
    {:else}
      <rect x={bx0} y={by0} width={body.w} height={body.h} rx="0.6" fill="#8d93a3" opacity="0.8" />
    {/if}

    <!-- legs: metal dots at every pin -->
    {#each pins as p}
      <circle cx={p.x} cy={p.y} r={PIN_DOT_R} fill="#d9dde4" stroke="#00000066" stroke-width="0.14" data-testid="pin-dot" data-pin={p.name} />
    {/each}
  </g>

  {#each pins as p}
    {#if hotPin === p.name}
      <circle cx={p.x} cy={p.y} r="1.35" fill="none" stroke="var(--accent)" stroke-width="0.3" data-testid="pin-hot" data-pin={p.name} />
    {/if}
  {/each}
  {#if tint}
    <rect x={bx0 - 0.3} y={by0 - 0.3} width={body.w + 0.6} height={body.h + 0.6} rx="0.9" fill="none" stroke={tint} stroke-width="0.3" stroke-dasharray="0.8 0.5" />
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
