<script lang="ts">
  // Pan/zoom SVG canvas. World units are mm; the SVG viewBox is derived from the view, so all vector
  // art and text re-rasterise sharply at every zoom (no CSS scaling).
  // Editing: breadboards and parts come from the CircuitStore. Wires will attach through the exported
  // hit-tests `pinAt` (board pins), `holeAt` (breadboard holes) and `partPinAt` (part pins), all in world mm.
  import { onMount } from 'svelte';
  import type { BoardData } from '../../board';
  import BoardArt from './BoardArt.svelte';
  import BreadboardArt from './BreadboardArt.svelte';
  import PartArt from './PartArt.svelte';
  import { boardPins, pinAt as hitTest, type Pin } from './pins';
  import { fitRect, gridPitch, panBy, toWorld, viewBox, zoomAt, type View } from './viewport';
  import { tipPlacement } from './tipPlacement';
  import {
    PITCH,
    bbContains,
    bbFits,
    bbRect,
    checkPlacement,
    holeById,
    holeWorld,
    nearestHole,
    originForCentre,
    partContains,
    partPinNear,
    type HoleHit,
  } from '../../circuit/geometry';
  import type { CircuitStore } from '../../circuit/store.svelte';
  import type { BB } from '../../circuit/types';

  let { data, leds, store }: { data: BoardData | null; leds?: Record<string, boolean>; store: CircuitStore } = $props();

  let el: HTMLElement;
  let w = $state(0);
  let h = $state(0);
  let view = $state<View>({ x: 0, y: 0, k: 1 });
  let hover = $state<Pin | null>(null);
  let hoverPin = $state<{ part: string; pin: string } | null>(null);
  let mouse = $state<[number, number]>([0, 0]);
  // Measured tip sizes (px), so tips can flip and clamp at the canvas edges.
  const pinTipSize = $state({ w: 0, h: 0 });
  const partTipSize = $state({ w: 0, h: 0 });
  const ghostTipSize = $state({ w: 0, h: 0 });
  const place = (size: { w: number; h: number }, offset: [number, number]) => tipPlacement(mouse, offset, { w, h }, size);
  let inside = $state(false);
  let dragging = $state(false);
  let fitted = '';

  const pins = $derived(data ? boardPins(data) : []);
  const pitch = $derived(gridPitch(view.k));
  const world = $derived(toWorld(view, mouse[0], mouse[1]));

  /** Fit board and breadboards into the viewport. Also bound to the top bar Fit button via `pinboard:fit`. */
  export function fit() {
    if (!data || !w || !h) return;
    let [x0, y0, x1, y1] = [0, 0, data.art.width_mm, data.art.height_mm];
    for (const b of store.bbs) {
      const r = bbRect(b, store.layouts[b.preset]);
      x0 = Math.min(x0, r.x0 * PITCH);
      y0 = Math.min(y0, r.y0 * PITCH);
      x1 = Math.max(x1, r.x1 * PITCH);
      y1 = Math.max(y1, r.y1 * PITCH);
    }
    view = fitRect([x0, y0, x1, y1], w, h, 72);
  }
  /** Board pin under a world point (mm), or null. For wires. */
  export const pinAt = (wx: number, wy: number, radius?: number) => hitTest(pins, wx, wy, radius);
  /** Breadboard hole nearest to a world point within `radius` mm (default 1.27), or null. For wires. */
  export const holeAt = (wx: number, wy: number, radius = 1.27): HoleHit | null =>
    nearestHole(store.bbs, store.layouts, wx, wy, radius);
  /** Part pin under a world point, or null. For wires. */
  export function partPinAt(wx: number, wy: number, radius = 1.27) {
    for (let i = store.parts.length - 1; i >= 0; i--) {
      const g = store.geom(store.parts[i]);
      const pin = g && partPinNear(g, wx, wy, radius);
      if (pin) return { part: store.parts[i].id, ...pin };
    }
    return null;
  }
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

  // ---- ghost while a tool is armed ----
  interface Ghost {
    kind: 'part' | 'bb';
    state: 'ok' | 'warn' | 'bad';
    component?: string;
    origin?: [number, number];
    turns?: number;
    anchor?: HoleHit;
    note?: string;
    bb?: BB;
  }
  const ghost = $derived.by((): Ghost | null => {
    const a = store.armed;
    if (!a || !inside || !store.ready) return null;
    const [wx, wy] = world;
    if (a.kind === 'bb') {
      const [x, y] = originForCentre(wx, wy, a.id, store.armedRot, store.layouts);
      const bb: BB = { id: -1, preset: a.id, x, y, rot: store.armedRot };
      return { kind: 'bb', bb, state: bbFits(bb, store.layouts, store.bbs, store.boardRect) ? 'ok' : 'bad' };
    }
    const def = store.defs[a.id];
    if (!def) return null;
    const hit = nearestHole(store.bbs, store.layouts, wx, wy, 2.2);
    const bb = hit && store.bbById(hit.bb);
    if (hit && bb) {
      const r = checkPlacement(store.layouts[bb.preset], def, hit.hole, store.armedRot, store.occupied(bb.id));
      const turns = (store.armedRot + bb.rot) % 4;
      if (r.ok) {
        return { kind: 'part', component: a.id, origin: [hit.x, hit.y], turns, anchor: hit, state: r.warning ? 'warn' : 'ok', note: r.warning ?? undefined };
      }
      return { kind: 'part', component: a.id, origin: [hit.x, hit.y], turns, state: 'bad', note: r.error ?? undefined };
    }
    return { kind: 'part', component: a.id, origin: [wx, wy], turns: store.armedRot, state: 'bad', note: 'Drop onto breadboard holes' };
  });

  async function placeArmed() {
    const g = ghost;
    const a = store.armed;
    if (!g || !a) return;
    if (g.kind === 'bb' && g.bb) {
      if (store.addBB(g.bb.preset, g.bb.x, g.bb.y, g.bb.rot) !== null) store.armed = null;
    } else if (g.kind === 'part') {
      if (g.anchor && g.state !== 'bad') await store.addPart(a.id, g.anchor.bb, g.anchor.hole, store.armedRot);
      else store.toast(g.note ? `${g.note}.` : 'Drop onto breadboard holes.', 'warn');
    }
  }

  // ---- pointer interaction ----
  type Drag =
    | { kind: 'pan' }
    | { kind: 'part'; id: string; grab: [number, number]; ctx: { done: boolean } }
    | { kind: 'bb'; id: number; start: [number, number]; origin: [number, number]; ctx: { done: boolean } };
  let drag: Drag | null = null;
  let dragBad = $state<[number, number] | null>(null); // red free ghost while a dragged part has no valid hole
  const pointers = new Map<number, [number, number]>();
  let pinchDist = 0;
  let downAt: [number, number] = [0, 0];

  function onwheel(e: WheelEvent) {
    e.preventDefault();
    const [sx, sy] = local(e);
    const unit = e.deltaMode === 1 ? 16 : 1;
    const dy = e.deltaY * unit;
    view = zoomAt(view, sx, sy, Math.exp(-dy * (e.ctrlKey ? 0.01 : 0.0018)));
  }

  function pick(wx: number, wy: number): { kind: 'part'; id: string } | { kind: 'bb'; id: number } | null {
    for (let i = store.parts.length - 1; i >= 0; i--) {
      const g = store.geom(store.parts[i]);
      if (g && partContains(g, wx, wy)) return { kind: 'part', id: store.parts[i].id };
    }
    for (let i = store.bbs.length - 1; i >= 0; i--) {
      const b = store.bbs[i];
      if (bbContains(b, store.layouts[b.preset], wx, wy)) return { kind: 'bb', id: b.id };
    }
    return null;
  }

  function ondown(e: PointerEvent) {
    if ((e.target as HTMLElement).closest('.zoom')) return;
    el.setPointerCapture(e.pointerId);
    const p = local(e);
    pointers.set(e.pointerId, p);
    mouse = p;
    inside = true;
    downAt = p;
    if (pointers.size === 2) {
      drag = null;
      dragging = false;
      const [a, b] = [...pointers.values()];
      pinchDist = Math.hypot(a[0] - b[0], a[1] - b[1]);
      return;
    }
    if (e.button === 2) {
      store.armed = null;
      return;
    }
    const [wx, wy] = toWorld(view, p[0], p[1]);
    if (e.button === 0 && store.armed) {
      void placeArmed();
      return;
    }
    const hit = e.button === 0 ? pick(wx, wy) : null;
    if (hit?.kind === 'part') {
      store.selection = hit;
      const g = store.geom(store.partById(hit.id)!)!;
      drag = { kind: 'part', id: hit.id, grab: [g.origin[0] - wx, g.origin[1] - wy], ctx: { done: false } };
    } else if (hit?.kind === 'bb') {
      store.selection = hit;
      const b = store.bbById(hit.id)!;
      drag = { kind: 'bb', id: hit.id, start: [wx, wy], origin: [b.x, b.y], ctx: { done: false } };
    } else {
      store.selection = null;
      drag = { kind: 'pan' };
      dragging = true;
    }
  }

  function onmove(e: PointerEvent) {
    const p = local(e);
    const prev = pointers.get(e.pointerId);
    mouse = p;
    inside = true;
    if (prev) pointers.set(e.pointerId, p);
    const [wx, wy] = toWorld(view, p[0], p[1]);
    if (prev && pointers.size === 2) {
      const [a, b] = [...pointers.values()];
      const d = Math.hypot(a[0] - b[0], a[1] - b[1]);
      if (pinchDist > 0) view = zoomAt(view, (a[0] + b[0]) / 2, (a[1] + b[1]) / 2, d / pinchDist);
      pinchDist = d;
      return;
    }
    if (prev && drag) {
      if (drag.kind === 'pan') view = panBy(view, p[0] - prev[0], p[1] - prev[1]);
      else if (Math.hypot(p[0] - downAt[0], p[1] - downAt[1]) > 3) moveDrag(drag, wx, wy);
      return;
    }
    if (pointers.size === 0) updateHover(wx, wy);
  }

  function moveDrag(d: Exclude<Drag, { kind: 'pan' }>, wx: number, wy: number) {
    if (d.kind === 'part') {
      const hit = nearestHole(store.bbs, store.layouts, wx + d.grab[0], wy + d.grab[1], 2.2);
      if (hit && store.movePart(d.id, hit.bb, hit.hole, d.ctx)) dragBad = null;
      else dragBad = [wx + d.grab[0], wy + d.grab[1]];
    } else {
      const x = d.origin[0] + Math.round((wx - d.start[0]) / PITCH);
      const y = d.origin[1] + Math.round((wy - d.start[1]) / PITCH);
      store.poseBB(d.id, x, y, undefined, d.ctx);
    }
  }

  function updateHover(wx: number, wy: number) {
    const r = Math.max(1.27, 8 / view.k);
    const pp = store.armed ? null : partPinAt(wx, wy, r);
    hoverPin = pp ? { part: pp.part, pin: pp.name } : null;
    hover = pp || store.armed ? null : hitTest(pins, wx, wy, r);
  }

  function onup(e: PointerEvent) {
    pointers.delete(e.pointerId);
    if (store.panelDrag) {
      store.panelDrag = false;
      void placeArmed().then(() => (store.armed = null));
    }
    drag = null;
    dragBad = null;
    dragging = false;
    pinchDist = 0;
  }
  function onleave() {
    inside = false;
    if (!pointers.size) {
      hover = null;
      hoverPin = null;
    }
  }

  // ---- keyboard ----
  function onkey(e: KeyboardEvent) {
    const t = e.target as HTMLElement | null;
    if (t && (t.tagName === 'INPUT' || t.tagName === 'TEXTAREA' || t.isContentEditable)) return;
    const mod = e.metaKey || e.ctrlKey;
    const k = e.key.toLowerCase();
    if (mod && k === 'z') {
      e.preventDefault();
      if (e.shiftKey) store.redo();
      else store.undo();
    } else if (mod && k === 'y') {
      e.preventDefault();
      store.redo();
    } else if (mod && k === 'd') {
      e.preventDefault();
      void store.duplicateSelected();
    } else if (mod) {
      return;
    } else if (k === 'r') {
      e.preventDefault();
      if (store.armed) store.armedRot = (store.armedRot + 1) % 4;
      else store.rotateSelected();
    } else if (e.key === 'Delete' || e.key === 'Backspace') {
      e.preventDefault();
      store.deleteSelected();
    } else if (e.key === 'Escape') {
      store.armed = null;
      store.panelDrag = false;
      store.selection = null;
    }
  }

  onMount(() => {
    el.addEventListener('wheel', onwheel, { passive: false });
    const onfit = () => fit();
    window.addEventListener('pinboard:fit', onfit);
    window.addEventListener('keydown', onkey);
    return () => {
      el.removeEventListener('wheel', onwheel);
      window.removeEventListener('pinboard:fit', onfit);
      window.removeEventListener('keydown', onkey);
    };
  });

  // Dot radius stays ~1.1 px on screen at any zoom.
  const dotR = $derived(1.1 / view.k);
  const sel = $derived(store.selection);

  const selPart = $derived.by(() => {
    if (sel?.kind !== 'part') return null;
    const p = store.partById(sel.id as string);
    const g = p && store.geom(p);
    return g ? { x: g.centre[0] - g.half[0] - 0.5, y: g.centre[1] - g.half[1] - 0.5, w: 2 * g.half[0] + 1, h: 2 * g.half[1] + 1 } : null;
  });
  // Rings for holes flagged by the last check or a placement warning.
  const rings = $derived.by(() => {
    const out: { x: number; y: number }[] = [];
    for (const [id, set] of store.highlight) {
      const b = store.bbById(id);
      const l = b && store.layouts[b.preset];
      if (!b || !l) continue;
      for (const hid of set) {
        const hole = holeById(l, hid);
        if (hole) {
          const [x, y] = holeWorld(b, l, hole);
          out.push({ x, y });
        }
      }
    }
    return out;
  });

  const ROLE: Record<string, string> = { anode: 'anode (+), long leg', cathode: 'cathode (-), flat side' };
  const partTip = $derived.by(() => {
    if (!hoverPin) return null;
    const p = store.partById(hoverPin.part);
    const def = p && store.defs[p.component];
    const g = p && store.geom(p);
    const pin = g?.pins.find((x) => x.name === hoverPin!.pin);
    if (!p || !def || !pin) return null;
    return { title: `${p.id}: ${ROLE[pin.name] ?? `pin ${pin.name}`}`, detail: `${def.display_name} in hole ${pin.hole}` };
  });
  const hoverPinOf = (id: string) => (hoverPin?.part === id ? hoverPin.pin : null);
  const ghostDef = $derived(ghost?.kind === 'part' && ghost.component ? store.defs[ghost.component] : null);
</script>

<main
  class="canvas"
  class:dragging
  class:armed={!!store.armed}
  data-testid="canvas"
  data-zoom={view.k.toFixed(3)}
  data-vx={view.x.toFixed(2)}
  data-vy={view.y.toFixed(2)}
  bind:this={el}
  bind:clientWidth={w}
  bind:clientHeight={h}
  onpointerdown={ondown}
  onpointermove={onmove}
  onpointerup={onup}
  onpointercancel={onup}
  onpointerleave={onleave}
  oncontextmenu={(e) => e.preventDefault()}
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
        <filter id="bb-shadow" x="-5%" y="-10%" width="110%" height="125%">
          <feDropShadow dx="0" dy="0.12" stdDeviation="0.18" flood-color="#0b1220" flood-opacity="0.28" />
        </filter>
        <filter id="glow-lg" x="-100%" y="-100%" width="300%" height="300%">
          <feGaussianBlur stdDeviation="1.6" />
        </filter>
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

      {#if store.ready}
        {#each store.bbs as b (b.id)}
          <BreadboardArt bb={b} layout={store.layouts[b.preset]} k={view.k} selected={sel?.kind === 'bb' && sel.id === b.id} />
        {/each}

        {#each rings as r}
          <circle cx={r.x} cy={r.y} r="0.95" fill="#e5484d" fill-opacity="0.22" stroke="#e5484d" stroke-width="0.22" data-testid="hole-ring" />
        {/each}

        {#each store.parts as p (p.id)}
          {@const g = store.geom(p)}
          {@const def = store.defs[p.component]}
          {#if g && def}
            <PartArt id={p.id} {def} origin={g.origin} turns={g.turns} props={p.props} lit={!!store.lit[p.id]} hotPin={hoverPinOf(p.id)} />
          {/if}
        {/each}

        {#if selPart}
          <rect x={selPart.x} y={selPart.y} width={selPart.w} height={selPart.h} rx="1" class="sel" data-testid="part-selection" />
        {/if}

        {#if ghost?.kind === 'bb' && ghost.bb}
          <BreadboardArt bb={ghost.bb} layout={store.layouts[ghost.bb.preset]} k={view.k} ghost={ghost.state === 'bad' ? 'bad' : 'ok'} />
        {:else if ghost?.kind === 'part' && ghostDef && ghost.origin}
          <PartArt def={ghostDef} origin={ghost.origin} turns={ghost.turns ?? 0} state={ghost.state} />
        {/if}
        {#if dragBad && sel?.kind === 'part'}
          {@const dp = store.partById(sel.id as string)}
          {#if dp}
            <PartArt def={store.defs[dp.component]} origin={dragBad} turns={store.geom(dp)?.turns ?? 0} state="bad" />
          {/if}
        {/if}
      {/if}
    </svg>
  {/if}

  {#if hover}
    <div class="tip" style:left="{place(pinTipSize, [14, 16]).left}px" style:top="{place(pinTipSize, [14, 16]).top}px" bind:clientWidth={pinTipSize.w} bind:clientHeight={pinTipSize.h} data-testid="pin-tip">
      <b>{hover.title}</b>
      {#if hover.detail}<span>{hover.detail}</span>{/if}
    </div>
  {:else if partTip}
    <div class="tip" style:left="{place(partTipSize, [14, 16]).left}px" style:top="{place(partTipSize, [14, 16]).top}px" bind:clientWidth={partTipSize.w} bind:clientHeight={partTipSize.h} data-testid="part-tip">
      <b>{partTip.title}</b>
      <span>{partTip.detail}</span>
    </div>
  {/if}
  {#if ghost && ghost.note && ghost.state !== 'ok'}
    <div class="tip {ghost.state}" style:left="{place(ghostTipSize, [16, 18]).left}px" style:top="{place(ghostTipSize, [16, 18]).top}px" bind:clientWidth={ghostTipSize.w} bind:clientHeight={ghostTipSize.h} data-testid="ghost-note">
      <span>{ghost.note}</span>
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
  .canvas.armed {
    cursor: crosshair;
  }
  svg {
    display: block;
  }
  .sel {
    fill: none;
    stroke: var(--accent);
    stroke-width: 0.28;
    stroke-dasharray: 0.9 0.6;
    pointer-events: none;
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
    max-width: 360px;
  }
  .tip.warn {
    border-color: #e8a23a;
  }
  .tip.bad {
    border-color: var(--danger);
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
