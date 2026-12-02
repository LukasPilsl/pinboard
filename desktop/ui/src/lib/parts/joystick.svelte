<script module lang="ts">
  import { Gamepad2 } from '@lucide/svelte';
  import type { PartMeta } from './types';
  const volts = (v: number) => `${(v * 5).toFixed(2)} V (${Math.round(v * 100)}%)`;
  export const part: PartMeta = {
    icon: Gamepad2,
    body: { anchor: 'below', margin: 0.9 },
    // The stick (a 2-axis drag) and the SW button are handled inside this module; these descriptors
    // give the defaults and the inspector sliders. `grab.r < 0` never grabs on the canvas.
    inputs: [
      { name: 'x', label: 'Joystick X', min: 0, max: 1, default: 0.5, gesture: 'drag-linear', grab: { r: -1 }, format: volts },
      { name: 'y', label: 'Joystick Y', min: 0, max: 1, default: 0.5, gesture: 'drag-linear', grab: { r: -1 }, format: volts },
    ],
  };
</script>

<script lang="ts">
  import { sim } from '../sim/sim.svelte';
  import type { ArtProps } from './types';
  let { pins, body, inputs, id }: ArtProps = $props();
  const bx0 = $derived(body.cx - body.w / 2);
  const by0 = $derived(body.cy - body.h / 2);
  /** Stick pivot and travel (mm): the cap moves +-TRAVEL on each axis. */
  const TRAVEL = 4.6;
  const pivotX = $derived(body.cx);
  const pivotY = $derived(by0 + 14);
  const x = $derived(inputs.x ?? 0.5);
  const y = $derived(inputs.y ?? 0.5);
  const swDown = $derived((inputs.sw ?? 0) >= 0.5);
  const capX = $derived(pivotX + (x - 0.5) * 2 * TRAVEL);
  const capY = $derived(pivotY + (y - 0.5) * 2 * TRAVEL);
  const LABEL: Record<string, string> = { gnd: 'GND', vcc: '+5V', vrx: 'VRX', vry: 'VRY', sw: 'SW' };
  const swX = $derived(bx0 + body.w - 4.2);
  const swY = $derived(by0 + body.h - 3.6);

  let frame: SVGGElement | undefined = $state();
  let grabbed = false;

  /** Pointer to the part's local frame (mm), whatever the zoom and rotation. */
  function local(e: PointerEvent): [number, number] | null {
    const m = frame?.getScreenCTM();
    if (!m) return null;
    const p = new DOMPoint(e.clientX, e.clientY).matrixTransform(m.inverse());
    return [p.x, p.y];
  }
  const axis = (d: number) => Math.min(1, Math.max(0, 0.5 + d / (2 * TRAVEL)));
  function drag(e: PointerEvent) {
    const p = local(e);
    if (!grabbed || !p || !id) return;
    sim.setInput(id, 'x', axis(p[0] - pivotX));
    sim.setInput(id, 'y', axis(p[1] - pivotY));
  }
  function grab(e: PointerEvent) {
    if (e.button !== 0 || !id) return;
    e.stopPropagation();
    grabbed = true;
    try {
      (e.currentTarget as Element).setPointerCapture(e.pointerId);
    } catch {
      // Synthetic pointer: moves still arrive on the cap itself.
    }
    drag(e);
  }
  /** The spring returns the stick to the centre. */
  function release() {
    if (!grabbed || !id) return;
    grabbed = false;
    sim.setInput(id, 'x', 0.5);
    sim.setInput(id, 'y', 0.5);
  }
  function press(e: PointerEvent) {
    if (!sim.running || !id || e.button !== 0) return;
    e.stopPropagation();
    try {
      (e.currentTarget as Element).setPointerCapture(e.pointerId);
    } catch {
      // Synthetic pointer: released by pointerup on the button itself.
    }
    sim.setInput(id, 'sw', 1);
  }
  const unpress = () => id && sim.setInput(id, 'sw', 0);
</script>

<g bind:this={frame}>
  <rect x={bx0} y={by0} width={body.w} height={body.h} rx="1" fill="#1d3f6e" stroke="#00000066" stroke-width="0.15" />
  <rect x={bx0 + 0.45} y={by0 + 0.45} width={body.w - 0.9} height={body.h - 0.9} rx="0.7" fill="none" stroke="#ffffff" stroke-opacity="0.14" stroke-width="0.12" />
  {#each pins as p}
    <text x={p.x} y={p.y + 2.2} font-size="1.05" text-anchor="middle" class="cap">{LABEL[p.name] ?? p.name}</text>
  {/each}
  <!-- gimbal base with the square gate -->
  <circle cx={pivotX} cy={pivotY} r="8.2" fill="#12161d" stroke="#00000088" stroke-width="0.2" />
  <circle cx={pivotX} cy={pivotY} r="7.2" fill="#262c36" />
  <rect x={pivotX - TRAVEL - 1.0} y={pivotY - TRAVEL - 1.0} width={2 * TRAVEL + 2} height={2 * TRAVEL + 2} rx="3" fill="#0b0d12" opacity="0.55" />
  <line x1={pivotX - 5.8} y1={pivotY} x2={pivotX + 5.8} y2={pivotY} stroke="#ffffff" stroke-opacity="0.12" stroke-width="0.15" />
  <line x1={pivotX} y1={pivotY - 5.8} x2={pivotX} y2={pivotY + 5.8} stroke="#ffffff" stroke-opacity="0.12" stroke-width="0.15" />
  <!-- stem shadow, then the cap -->
  <line x1={pivotX} y1={pivotY} x2={capX} y2={capY} stroke="#0b0d12" stroke-width="2.6" stroke-linecap="round" opacity="0.7" />
  <g data-testid="joystick-cap" data-x={x.toFixed(2)} data-y={y.toFixed(2)}>
    <circle
      cx={capX}
      cy={capY}
      r="4.3"
      fill="#3a414d"
      stroke="#00000099"
      stroke-width="0.2"
      class="stick"
      onpointerdown={grab}
      onpointermove={drag}
      onpointerup={release}
      onpointercancel={release}
      onlostpointercapture={release}
      role="slider"
      tabindex="-1"
      aria-valuenow={Math.round(x * 100)}
      aria-label="Joystick stick"
      data-testid="joystick-grab"
    />
    <circle cx={capX} cy={capY} r="3.2" fill="#555d6c" pointer-events="none" />
    <circle cx={capX} cy={capY} r="2.2" fill="#444b58" stroke="#ffffff" stroke-opacity="0.15" stroke-width="0.15" pointer-events="none" />
    <circle cx={capX - 1.1} cy={capY - 1.3} r="0.9" fill="#ffffff" opacity="0.22" pointer-events="none" />
  </g>
  <!-- SW: push button on the module, pressed while the simulation runs -->
  <circle cx={swX} cy={swY} r="2.6" fill="#0b0d12" opacity="0.5" />
  <circle
    cx={swX}
    cy={swY}
    r={swDown ? 1.85 : 2.1}
    fill={swDown ? '#e8a23a' : '#c9ced6'}
    stroke="#00000088"
    stroke-width="0.18"
    class:live={sim.running}
    onpointerdown={press}
    onpointerup={unpress}
    onpointercancel={unpress}
    onlostpointercapture={unpress}
    role="button"
    tabindex="-1"
    aria-pressed={swDown}
    aria-label="Joystick button"
    data-testid="joystick-sw"
    data-pressed={swDown}
  />
  <text x={swX - 3.4} y={swY + 0.4} font-size="1.05" text-anchor="end" class="cap">SW</text>
</g>

<style>
  .cap {
    font-family: var(--font);
    font-weight: 700;
    fill: #f2f6f7;
    opacity: 0.8;
    pointer-events: none;
    user-select: none;
  }
  .stick {
    cursor: grab;
  }
  .stick:active {
    cursor: grabbing;
  }
  .live {
    cursor: pointer;
  }
  circle:focus {
    outline: none;
  }
</style>
