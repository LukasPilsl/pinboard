<script lang="ts">
  // Part wrapper in the footprint frame (mm, pin 0 at the origin), rotated by quarter turns.
  // The drawing itself comes from the part's art module (src/lib/parts, found by registry.ts);
  // this file only adds the transform, data attributes, leg dots, hot-pin ring and ghost tint.
  // The drawn body is exactly the hit box (partBody.ts); halo, ghost tint and hot-pin ring are
  // decoration outside the `part-art` group.
  import type { ComponentDef } from '../../circuit/types';
  import { registry } from '../../parts/registry';
  import { PIN_DOT_R, localBody } from './partBody';

  interface Props {
    def: ComponentDef;
    origin: [number, number];
    turns: number;
    props?: Record<string, any>;
    /** Input values by name from the simulation (missing ones use the module's defaults). */
    inputs?: Record<string, number>;
    /** Output values by name (`brightness` 0..1 for LEDs). */
    outputs?: Record<string, number>;
    state?: 'ok' | 'warn' | 'bad' | null; // ghost tint
    id?: string;
    hotPin?: string | null;
    /** Free-standing on the ground: rings around the terminals so they read as wire targets. */
    free?: boolean;
  }
  let { def, origin, turns, props = {}, inputs: inputsIn = {}, outputs = {}, state = null, id, hotPin = null, free = false }: Props = $props();

  const Art = $derived(registry.art(def));
  const meta = $derived(registry.meta(def));
  const inputs = $derived({ ...Object.fromEntries((meta.inputs ?? []).map((i) => [i.name, i.default])), ...inputsIn });
  const level = $derived(outputs.brightness ?? 0);
  const lit = $derived(level > 0.05);
  const pressed = $derived((inputs.pressed ?? 0) >= 0.5);

  const p0 = $derived(def.pins[0]);
  const pins = $derived(def.pins.map((p) => ({ name: p.name, x: p.x_mm - p0.x_mm, y: p.y_mm - p0.y_mm })));
  const body = $derived(localBody(def));
  const bx0 = $derived(body.cx - body.w / 2);
  const by0 = $derived(body.cy - body.h / 2);
  const tint = $derived(state === 'bad' ? '#e5484d' : state === 'warn' ? '#e8a23a' : state === 'ok' ? '#3dc47e' : null);
  const artProps = $derived({ def, pins, body, props, inputs, outputs });
</script>

<g
  class="part"
  data-testid={state ? 'part-ghost' : 'part'}
  data-part={id}
  data-component={def.name}
  data-lit={lit}
  data-level={level.toFixed(2)}
  data-outputs={JSON.stringify(outputs)}
  data-pressed={pressed}
  opacity={state ? 0.78 : 1}
  transform={`translate(${origin[0]} ${origin[1]}) rotate(${turns * 90})`}
>
  {#if meta.halo}
    <Art {...artProps} id={id} layer="halo" />
  {/if}

  <g data-testid="part-art">
    <Art {...artProps} id={id} layer="body" />

    <!-- legs: metal dots at every pin -->
    {#each pins as p}
      <circle cx={p.x} cy={p.y} r={PIN_DOT_R} fill="#d9dde4" stroke="#00000066" stroke-width="0.14" data-testid="pin-dot" data-pin={p.name} />
    {/each}
  </g>

  {#if free}
    {#each pins as p}
      <circle cx={p.x} cy={p.y} r="1.2" fill="none" stroke="var(--accent)" stroke-opacity="0.55" stroke-width="0.22" data-testid="pin-ring" data-pin={p.name} />
    {/each}
  {/if}
  {#each pins as p}
    {#if hotPin === p.name}
      <circle cx={p.x} cy={p.y} r="1.35" fill="none" stroke="var(--accent)" stroke-width="0.3" data-testid="pin-hot" data-pin={p.name} />
    {/if}
  {/each}
  {#if tint}
    <rect x={bx0 - 0.3} y={by0 - 0.3} width={body.w + 0.6} height={body.h + 0.6} rx="0.9" fill="none" stroke={tint} stroke-width="0.3" stroke-dasharray="0.8 0.5" />
  {/if}
</g>
