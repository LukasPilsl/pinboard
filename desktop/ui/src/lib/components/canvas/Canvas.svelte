<script lang="ts">
  // Pan/zoom SVG canvas. World units are mm; the SVG viewBox is derived from the view, so all vector
  // art and text re-rasterise sharply at every zoom (no CSS scaling).
  import { onMount } from 'svelte';
  import type { BoardData } from '../../board';
  import BoardArt from './BoardArt.svelte';
  import { boardPins, pinAt as hitTest, type Pin } from './pins';
  import { fitRect, gridPitch, panBy, toWorld, viewBox, zoomAt, type View } from './viewport';

  let { data, leds }: { data: BoardData | null; leds?: Record<string, boolean> } = $props();

  let el: HTMLElement;
  let w = $state(0);
  let h = $state(0);
  let view = $state<View>({ x: 0, y: 0, k: 1 });
  let hover = $state<Pin | null>(null);
  let mouse = $state<[number, number]>([0, 0]);
  let dragging = $state(false);
  let fitted = '';

  const pins = $derived(data ? boardPins(data) : []);
  const pitch = $derived(gridPitch(view.k));

  /** Fit the board into the viewport. Also bound to the top bar Fit button via the `pinboard:fit` event. */
  export function fit() {
    if (!data || !w || !h) return;
    view = fitRect([0, 0, data.art.width_mm, data.art.height_mm], w, h, 72);
  }
  /** Pin under a world point (mm), or null. For wires. */
  export const pinAt = (wx: number, wy: number, radius?: number) => hitTest(pins, wx, wy, radius);
  export const getPins = () => pins;
  export const getView = () => view;
  export const screenToWorld = (sx: number, sy: number) => toWorld(view, sx, sy);
  export function zoomBy(factor: number) {
    view = zoomAt(view, w / 2, h / 2, factor);
  }

  $effect(() => {
    // First fit once the size and the board are known; switching boards refits.
    if (data && w && h && fitted !== data.id) {
      fitted = data.id;
      fit();
    }
  });

  const local = (e: { clientX: number; clientY: number }): [number, number] => {
    const r = el.getBoundingClientRect();
    return [e.clientX - r.left, e.clientY - r.top];
  };

  const pointers = new Map<number, [number, number]>();
  let pinchDist = 0;

  function onwheel(e: WheelEvent) {
    e.preventDefault();
    const [sx, sy] = local(e);
    const unit = e.deltaMode === 1 ? 16 : 1;
    const dy = e.deltaY * unit;
    const factor = Math.exp((-dy * (e.ctrlKey ? 0.01 : 0.0018)) );
    view = zoomAt(view, sx, sy, factor);
  }

  function ondown(e: PointerEvent) {
    el.setPointerCapture(e.pointerId);
    pointers.set(e.pointerId, local(e));
    dragging = pointers.size === 1;
    if (pointers.size === 2) {
      const [a, b] = [...pointers.values()];
      pinchDist = Math.hypot(a[0] - b[0], a[1] - b[1]);
    }
  }
  function onmove(e: PointerEvent) {
    const p = local(e);
    mouse = p;
    const prev = pointers.get(e.pointerId);
    if (prev) {
      pointers.set(e.pointerId, p);
      if (pointers.size === 1) {
        view = panBy(view, p[0] - prev[0], p[1] - prev[1]);
      } else if (pointers.size === 2) {
        const [a, b] = [...pointers.values()];
        const d = Math.hypot(a[0] - b[0], a[1] - b[1]);
        if (pinchDist > 0) view = zoomAt(view, (a[0] + b[0]) / 2, (a[1] + b[1]) / 2, d / pinchDist);
        pinchDist = d;
      }
    }
    if (!dragging && pointers.size === 0) {
      const [wx, wy] = toWorld(view, p[0], p[1]);
      hover = hitTest(pins, wx, wy, Math.max(1.27, 8 / view.k));
    }
  }
  function onup(e: PointerEvent) {
    pointers.delete(e.pointerId);
    dragging = pointers.size === 1;
    if (!pointers.size) dragging = false;
  }
  function onleave() {
    if (!pointers.size) hover = null;
  }

  onMount(() => {
    el.addEventListener('wheel', onwheel, { passive: false });
    const onfit = () => fit();
    window.addEventListener('pinboard:fit', onfit);
    return () => {
      el.removeEventListener('wheel', onwheel);
      window.removeEventListener('pinboard:fit', onfit);
    };
  });

  // Dot radius stays ~1.1 px on screen at any zoom.
  const dotR = $derived(1.1 / view.k);
</script>

<main
  class="canvas"
  class:dragging
  data-testid="canvas"
  data-zoom={view.k.toFixed(3)}
  bind:this={el}
  bind:clientWidth={w}
  bind:clientHeight={h}
  onpointerdown={ondown}
  onpointermove={onmove}
  onpointerup={onup}
  onpointercancel={onup}
  onpointerleave={onleave}
>
  {#if w && h}
    <svg width={w} height={h} viewBox={viewBox(view, w, h)} role="img" aria-label={data?.board.name ?? 'Canvas'}>
      <defs>
        <pattern id="grid" width={pitch} height={pitch} patternUnits="userSpaceOnUse">
          <circle cx="0" cy="0" r={dotR} fill="var(--canvas-dot)" />
          <circle cx={pitch} cy="0" r={dotR} fill="var(--canvas-dot)" />
          <circle cx="0" cy={pitch} r={dotR} fill="var(--canvas-dot)" />
          <circle cx={pitch} cy={pitch} r={dotR} fill="var(--canvas-dot)" />
        </pattern>
      </defs>
      <rect
        x={-view.x / view.k - pitch}
        y={-view.y / view.k - pitch}
        width={w / view.k + 2 * pitch}
        height={h / view.k + 2 * pitch}
        fill="url(#grid)"
      />
      {#if data}
        <BoardArt {data} {pins} k={view.k} {leds} {hover} />
      {/if}
    </svg>
  {/if}

  {#if hover}
    <div class="tip" style:left="{mouse[0] + 14}px" style:top="{mouse[1] + 16}px" data-testid="pin-tip">
      <b>{hover.title}</b>
      {#if hover.detail}<span>{hover.detail}</span>{/if}
    </div>
  {/if}

  <div class="zoom" data-testid="zoom-level">
    <button aria-label="Zoom out" onclick={() => zoomBy(1 / 1.25)}>-</button>
    <span>{Math.round((view.k / (w && data ? fitRect([0, 0, data.art.width_mm, data.art.height_mm], w, h, 72).k : 1)) * 100)}%</span>
    <button aria-label="Zoom in" onclick={() => zoomBy(1.25)}>+</button>
  </div>
</main>

<style>
  .canvas {
    flex: 1;
    position: relative;
    overflow: hidden;
    background: var(--canvas);
    cursor: grab;
    touch-action: none;
    user-select: none;
  }
  .canvas.dragging {
    cursor: grabbing;
  }
  svg {
    display: block;
  }
  .tip {
    position: absolute;
    pointer-events: none;
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 7px 10px;
    border-radius: var(--radius-sm);
    background: var(--surface);
    border: 1px solid var(--border);
    box-shadow: var(--shadow-md);
    font-size: 12.5px;
    color: var(--text);
    white-space: nowrap;
  }
  .tip span {
    color: var(--text-2);
    font-size: 11.5px;
  }
  .zoom {
    position: absolute;
    right: 16px;
    bottom: 16px;
    display: flex;
    align-items: center;
    gap: 2px;
    padding: 3px;
    border-radius: var(--radius-pill);
    background: var(--surface);
    border: 1px solid var(--border);
    box-shadow: var(--shadow-sm);
    font-size: 12px;
    color: var(--text-2);
  }
  .zoom span {
    min-width: 46px;
    text-align: center;
    font-variant-numeric: tabular-nums;
  }
  .zoom button {
    width: 26px;
    height: 26px;
    border-radius: 50%;
    color: var(--text-2);
    font-size: 16px;
    line-height: 1;
  }
  .zoom button:hover {
    background: var(--surface-hover);
  }
</style>
