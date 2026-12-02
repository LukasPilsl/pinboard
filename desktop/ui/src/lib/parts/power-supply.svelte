<script module lang="ts">
  import { Zap } from '@lucide/svelte';
  import type { PartMeta } from './types';
  /** Full scale of the dial; matches `max_voltage_v` in components/power-supply/component.toml. */
  const MAX_V = 12;
  export const part: PartMeta = {
    icon: Zap,
    body: { anchor: 'below', margin: 1.5 },
    inputs: [
      {
        name: 'voltage',
        label: 'Output voltage',
        min: 0,
        max: 1,
        default: 5 / MAX_V,
        gesture: 'drag-linear',
        step: 0.005,
        // The dial in the middle of the front panel; the panel corners still move the part.
        grab: { r: 6.2 },
        format: (v) => `${(v * MAX_V).toFixed(2)} V`,
      },
    ],
  };
</script>

<script lang="ts">
  import type { ArtProps } from './types';
  let { pins, body, inputs }: ArtProps = $props();
  const v = $derived(Math.min(1, Math.max(0, inputs.voltage ?? 5 / MAX_V)));
  const volts = $derived(v * MAX_V);
  const bx0 = $derived(body.cx - body.w / 2);
  const by0 = $derived(body.cy - body.h / 2);
  const bx1 = $derived(bx0 + body.w);
  const plus = $derived(pins.find((p) => p.name === 'plus') ?? pins[0]);
  const minus = $derived(pins.find((p) => p.name === 'minus') ?? pins[1]);
  // Dial: 270 degrees of travel from -135 (0 V) to +135 (12 V), pointer straight up at 6 V.
  const kx = $derived(body.cx);
  const ky = $derived(by0 + 17.0);
  const KR = 4.3;
  const angle = $derived(-135 + 270 * v);
  const ticks = Array.from({ length: 13 }, (_, i) => i);
  const at = (deg: number, r: number): [number, number] => {
    const a = ((deg - 90) * Math.PI) / 180;
    return [kx + r * Math.cos(a), ky + r * Math.sin(a)];
  };
  const C = { panel: '#3b414c', panelHi: '#4b525f', bezel: '#222730', lcd: '#101a14', amber: '#ffb000', ink: '#e8ebf0', red: '#d63b3b' };
</script>

<!-- front panel -->
<rect x={bx0} y={by0} width={body.w} height={body.h} rx="1.6" fill={C.panel} stroke="#000000aa" stroke-width="0.18" />
<rect x={bx0 + 0.5} y={by0 + 0.5} width={body.w - 1} height="1" rx="0.5" fill={C.panelHi} opacity="0.8" />
<!-- readout -->
<rect x={bx0 + 2} y={by0 + 2.4} width="10.8" height="7.4" rx="0.8" fill={C.bezel} />
<rect x={bx0 + 2.5} y={by0 + 2.9} width="9.8" height="6.4" rx="0.5" fill={C.lcd} />
<text x={bx0 + 11.3} y={by0 + 7.7} font-size="3.7" font-weight="700" text-anchor="end" fill={C.amber} font-family="ui-monospace, Menlo, Consolas, monospace" data-testid="psu-readout">{volts.toFixed(2)}</text>
<text x={bx0 + 11.9} y={by0 + 8.8} font-size="1.5" font-weight="700" text-anchor="end" fill={C.amber} font-family="system-ui, sans-serif" opacity="0.9">V</text>
<!-- silkscreen -->
<text x={bx1 - 2} y={by0 + 4.6} font-size="1.7" font-weight="700" text-anchor="end" fill={C.ink} font-family="system-ui, sans-serif" opacity="0.8">0 - 12 V</text>
<text x={bx1 - 2} y={by0 + 7.0} font-size="1.4" text-anchor="end" fill={C.ink} font-family="system-ui, sans-serif" opacity="0.6">DC SUPPLY</text>
<!-- binding posts under the pins: plus red, minus black -->
<circle cx={plus.x} cy={plus.y} r="1.38" fill={C.red} stroke="#00000099" stroke-width="0.14" />
<circle cx={plus.x} cy={plus.y} r="0.95" fill="#ff6f6f" opacity="0.55" />
<circle cx={minus.x} cy={minus.y} r="1.38" fill="#15171c" stroke="#00000099" stroke-width="0.14" />
<circle cx={minus.x} cy={minus.y} r="0.95" fill="#4a4f5a" opacity="0.7" />
<text x={plus.x} y={plus.y + 3.5} font-size="2" font-weight="800" text-anchor="middle" fill={C.ink} font-family="system-ui, sans-serif">+</text>
<text x={minus.x} y={minus.y + 3.5} font-size="2" font-weight="800" text-anchor="middle" fill={C.ink} font-family="system-ui, sans-serif">&#8722;</text>
<!-- dial -->
<g data-testid="psu-knob" data-voltage={volts.toFixed(2)}>
  {#each ticks as i}
    {@const a = -135 + (270 * i) / 12}
    {@const p1 = at(a, KR + 0.8)}
    {@const p2 = at(a, KR + (i % 3 === 0 ? 1.9 : 1.4))}
    <line x1={p1[0]} y1={p1[1]} x2={p2[0]} y2={p2[1]} stroke={C.ink} stroke-width={i % 3 === 0 ? 0.2 : 0.13} opacity="0.7" />
  {/each}
  <circle cx={kx} cy={ky} r={KR + 0.35} fill="#15181e" />
  <circle cx={kx} cy={ky} r={KR} fill="#d7dbe3" stroke="#00000088" stroke-width="0.15" />
  <circle cx={kx} cy={ky} r={KR - 0.9} fill="#bfc5cf" />
  <ellipse cx={kx - 1} cy={ky - 1.4} rx="2.2" ry="1.3" fill="#ffffff" opacity="0.3" />
  <g transform={`rotate(${angle} ${kx} ${ky})`}>
    <line x1={kx} y1={ky - 0.9} x2={kx} y2={ky - KR + 0.35} stroke="#c0392b" stroke-width="0.55" stroke-linecap="round" />
  </g>
</g>
