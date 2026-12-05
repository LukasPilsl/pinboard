<script lang="ts">
  import { e12Values, fmtOhm, LED_COLORS } from '../../units';
  // Pan/zoom SVG canvas. World units are mm; the SVG viewBox is derived from the view, so all vector
  // art and text re-rasterise sharply at every zoom (no CSS scaling).
  // Editing: breadboards and parts come from the CircuitStore. Wires will attach through the exported
  // hit-tests `pinAt` (board pins), `holeAt` (breadboard holes) and `partPinAt` (part pins), all in world mm.
  import { onMount } from 'svelte';
  import type { BoardData } from '../../board';
  import BoardArt from './BoardArt.svelte';
  import BreadboardArt from './BreadboardArt.svelte';
  import PartArt from './PartArt.svelte';
  import { pinHitRadius } from './partBody';
  import { registry } from '../../parts/registry';
  import type { InputDef } from '../../parts/types';
  import { clampInput, clickValue, dragValue, formatInput, pickInput } from './gestures';
  import WireArt from './WireArt.svelte';
  import { boardPins, pinAt as hitTest, type Pin } from './pins';
  import { isPlainKey, isTypingTarget } from '../../keys';
  import { fitRect, gridPitch, panBy, toWorld, viewBox, zoomAt, type View } from './viewport';
  import { tipPlacement, wirePickerPlacement } from './tipPlacement';
  import {
    PITCH,
    bbContains,
    bbFits,
    bbRect,
    checkPlacement,
    holeById,
    groundRect,
    holeWorld,
    mountOf,
    nearestHole,
    originForCentre,
    partContains,
    partPinNear,
    snapGround,
    type HoleHit,
  } from '../../circuit/geometry';
  import type { CircuitStore } from '../../circuit/store.svelte';
  import { sim } from '../../sim/sim.svelte';
  import { mergeOutputs } from '../../sim/outputs';
  import type { BB } from '../../circuit/types';
  import ProbeLayer from '../../instruments/multimeter/ProbeLayer.svelte';
  import { setProbeHost } from '../../instruments/multimeter/host';
  import {
    WIRE_COLORS,
    defaultColor,
    nearestSegment,
    pickTarget,
    routeWire,
    sameEnd,
    gridLines,
    snapPoint,
    snapAxis,
    isMovableSegment,
    moveSegment,
    segmentMoveAxis,
    type Pt,
    type Target,
  } from '../../circuit/wires';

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
  const wireTipSize = $state({ w: 0, h: 0 });
  const place = (size: { w: number; h: number }, offset: [number, number]) => tipPlacement(mouse, offset, { w, h }, size);
  let inside = $state(false);
  let dragging = $state(false);
  let fitted = '';

  const pins = $derived(data ? boardPins(data) : []);
  $effect(() => {
    store.boardPins = pins;
  });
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
    for (const p of store.parts) {
      const g = p.ground ? store.geom(p) : null;
      if (!g) continue;
      const r = groundRect(g);
      x0 = Math.min(x0, r.x0);
      y0 = Math.min(y0, r.y0);
      x1 = Math.max(x1, r.x1);
      y1 = Math.max(y1, r.y1);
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

  // ---- wires ----
  /** Snap radius in mm: generous (about 14 px), never below 1.8 mm. */
  const snapR = () => Math.max(1.8, 14 / view.k);
  /** Everything a wire end can plug into near a world point: board pins, breadboard holes, part pins. */
  export function wireTarget(wx: number, wy: number, radius = snapR()): Target | null {
    const c: Target[] = [];
    for (const p of pins) {
      if (Math.abs(p.x - wx) <= radius && Math.abs(p.y - wy) <= radius)
        c.push({ end: { kind: 'board', pin: p.name, slot: p.id }, x: p.x, y: p.y, title: p.title, detail: p.detail, prio: 0 });
    }
    const h = holeAt(wx, wy, radius);
    if (h) c.push({ end: { kind: 'hole', bb: h.bb, hole: h.hole }, x: h.x, y: h.y, title: `Hole ${h.hole}`, detail: `Breadboard ${h.bb + 1}`, prio: 1 });
    const pp = partPinAt(wx, wy, radius);
    if (pp) c.push({ end: { kind: 'part', part: pp.part, pin: pp.name }, x: pp.x, y: pp.y, title: `${pp.part}: ${pp.name}`, detail: pp.hole ? `Hole ${pp.hole}` : 'Free-standing', prio: 2 });
    return pickTarget(c, wx, wy, radius);
  }
  // Multimeter probes: lets a drag started in the instrument flyout snap to the same targets as wires.
  $effect(() => {
    setProbeHost({
      contains: (x, y) => {
        const r = el.getBoundingClientRect();
        return x >= r.left && x <= r.right && y >= r.top && y <= r.bottom;
      },
      targetAt: (x, y) => {
        const [sx, sy] = local({ clientX: x, clientY: y });
        const [wx, wy] = toWorld(view, sx, sy);
        return wireTarget(wx, wy);
      },
    });
    return () => setProbeHost(null);
  });
  // Hole rows/columns of every breadboard plus board pins: wire bends snap to the 0.1 inch grid in their phase.
  const lineSets = $derived.by(() => {
    const xs: number[] = [];
    const ys: number[] = [];
    for (const b of store.bbs) {
      const l = store.layouts[b.preset];
      if (!l) continue;
      for (const h of l.holes) {
        const [x, y] = holeWorld(b, l, h);
        xs.push(x);
        ys.push(y);
      }
    }
    for (const p of pins) {
      xs.push(p.x);
      ys.push(p.y);
    }
    return { x: gridLines(xs), y: gridLines(ys) };
  });
  const lineX = $derived(lineSets.x);
  const lineY = $derived(lineSets.y);
  let altDown = false;
  const snap = (p: Pt, free = altDown): Pt => snapPoint(p, lineX, lineY, free);
  let wireHover = $state<Target | null>(null);
  let drawing = $state<{ from: Target; via: Pt[]; dragged: boolean } | null>(null);
  const wireMode = $derived(store.armed?.kind === 'wire');
  const drawPath = $derived.by(() => {
    if (!drawing) return null;
    const end: Pt = wireHover ? [wireHover.x, wireHover.y] : snap(world);
    const from: Pt = [drawing.from.x, drawing.from.y];
    return routeWire(from, end, { via: drawing.via, mid: null });
  });
  function finishDrawing(t: Target) {
    const d = drawing;
    if (!d || sameEnd(t.end, d.from.end)) return;
    drawing = null;
    store.addWire(d.from.end, t.end, d.via);
  }
  function cancelDrawing() {
    drawing = null;
    wireHover = null;
  }
  const wirePick = (wx: number, wy: number): string | null => {
    const tol = Math.max(1, 6 / view.k);
    for (let i = store.wires.length - 1; i >= 0; i--) {
      const path = store.wirePath(store.wires[i]);
      if (path && nearestSegment(path, [wx, wy]).dist <= tol) return store.wires[i].id;
    }
    return null;
  };
  const selWire = $derived(store.selection?.kind === 'wire' ? store.wireById(store.selection.id as string) : undefined);
  const selPath = $derived(selWire ? store.wirePath(selWire) : null);
  /** Handles of the selected wire: ends, the bend handle of an automatic route, waypoints. */
  const handles = $derived.by(() => {
    if (!selWire || !selPath) return null;
    const bend =
      !selWire.via.length && selPath.length === 4
        ? { x: (selPath[1][0] + selPath[2][0]) / 2, y: (selPath[1][1] + selPath[2][1]) / 2, axis: (selPath[1][0] === selPath[2][0] ? 'x' : 'y') as 'x' | 'y' }
        : null;
    return { a: selPath[0], b: selPath[selPath.length - 1], bend, via: selWire.via };
  });
  const LED_HEX: Record<string, string> = { red: '#e5484d', green: '#2fb46a', yellow: '#f2c230', blue: '#3d7bf0', white: '#f4f4ee' };
  const inspPart = $derived(store.selection?.kind === 'part' ? store.parts.find((p) => p.id === store.selection!.id) : undefined);
  const inspKind = $derived(inspPart ? (store.defs[inspPart.component]?.behavior.type as string) : '');
  const inspAt = $derived.by(() => {
    const g = inspPart ? store.geom(inspPart) : null;
    return g ? { x: view.x + g.origin[0] * view.k, y: view.y + g.origin[1] * view.k } : null;
  });
  const selOhms = $derived(inspPart ? (inspPart.props.resistance_ohm ?? (store.defs[inspPart.component]?.behavior.resistance_ohm as number) ?? 220) : 220);
  const selLedColor = $derived(inspPart ? (inspPart.props.color ?? (store.defs[inspPart.component]?.behavior.color as string) ?? 'red') : 'red');
  const ohmChoices = $derived(e12Values().includes(selOhms) ? e12Values() : [selOhms, ...e12Values()].sort((a, b) => a - b));
  // The colour picker sits beside the wire's first endpoint, off every segment, so it never
  // covers the middle of the wire (where users grab segments).
  const wirePickSize = $state({ w: 0, h: 0 });
  const pickerAt = $derived.by(() => {
    if (!selPath) return null;
    const pts = selPath.map((p) => [view.x + p[0] * view.k, view.y + p[1] * view.k] as [number, number]);
    return wirePickerPlacement(pts, { w, h }, wirePickSize);
  });
  function handleHit(wx: number, wy: number): Drag | null {
    const hs = handles;
    if (!hs || !selWire) return null;
    const r = Math.max(1.5, 10 / view.k);
    const near = (p: Pt) => Math.hypot(p[0] - wx, p[1] - wy) <= r;
    const ctx = { done: false };
    if (near(hs.a)) return { kind: 'wend', id: selWire.id, which: 'a', ctx };
    if (near(hs.b)) return { kind: 'wend', id: selWire.id, which: 'b', ctx };
    if (hs.bend && near([hs.bend.x, hs.bend.y])) return { kind: 'wmid', id: selWire.id, axis: hs.bend.axis, ctx };
    const vi = hs.via.findIndex((p) => near(p));
    if (vi >= 0) return { kind: 'wvia', id: selWire.id, index: vi, ctx };
    // Any segment of the selected wire; end segments grow a stub so the pin stays attached.
    if (selPath) {
      const tol = Math.max(1, 6 / view.k);
      const { index, dist } = nearestSegment(selPath, [wx, wy]);
      if (dist <= tol && isMovableSegment(selPath, index)) {
        return { kind: 'wseg', id: selWire.id, index, base: selPath, auto: !selWire.via.length && selPath.length === 4 && index === 1, ctx };
      }
    }
    return null;
  }
  /** Cursor over a draggable wire segment of the selected wire. */
  let segCursor = $state<'ew-resize' | 'ns-resize' | null>(null);
  function setWireSegment(d: Extract<Drag, { kind: 'wseg' }>, wx: number, wy: number, free: boolean) {
    const ax = segmentMoveAxis(d.base, d.index);
    const raw = ax === 'x' ? wx : wy;
    const v = free ? raw : snapAxis(raw, ax === 'x' ? lineX : lineY);
    if (d.auto) {
      store.setWireMid(d.id, ax, v, d.ctx);
      return;
    }
    const np = moveSegment(d.base, d.index, v);
    if (np) store.setWireVia(d.id, np.slice(1, -1), d.ctx);
  }
  function ondblclick(e: MouseEvent) {
    if ((e.target as HTMLElement).closest('.zoom, .wirepicker, .inputbar')) return;
    const [wx, wy] = toWorld(view, ...local(e));
    const hit = handleHit(wx, wy);
    if (hit?.kind === 'wvia' && selWire) {
      store.setWireVia(selWire.id, selWire.via.filter((_, i) => i !== hit.index));
      return;
    }
    const id = wirePick(wx, wy);
    const w = id ? store.wireById(id) : undefined;
    const path = w && store.wirePath(w);
    if (!w || !path) return;
    const p: Pt = snap([wx, wy], e.altKey);
    const seg = nearestSegment(path, p).index;
    const rank = (q: Pt) => nearestSegment(path, q).index;
    let at = w.via.findIndex((q) => rank(q) > seg);
    if (at < 0) at = w.via.length;
    store.setWireVia(w.id, [...w.via.slice(0, at), p, ...w.via.slice(at)]);
    store.selection = { kind: 'wire', id: w.id };
  }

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
    /** Part stands on the ground (`origin` is its snapped pin 0). */
    ground?: boolean;
  }
  const ghost = $derived.by((): Ghost | null => {
    const a = store.armed;
    if (!a || a.kind === 'wire' || !inside || !store.ready) return null;
    const [wx, wy] = world;
    if (a.kind === 'bb') {
      const [x, y] = originForCentre(wx, wy, a.id, store.armedRot, store.layouts);
      const bb: BB = { id: -1, preset: a.id, x, y, rot: store.armedRot };
      return { kind: 'bb', bb, state: bbFits(bb, store.layouts, store.bbs, store.boardRect) ? 'ok' : 'bad' };
    }
    const def = store.defs[a.id];
    if (!def) return null;
    const mount = mountOf(def);
    // Free-only parts never plug into holes; breadboard and `any` parts do when a leg set fits.
    const hit = mount === 'free' ? null : nearestHole(store.bbs, store.layouts, wx, wy, 2.2);
    const bb = hit && store.bbById(hit.bb);
    if (hit && bb) {
      const r = checkPlacement(store.layouts[bb.preset], def, hit.hole, store.armedRot, store.occupied(bb.id));
      const turns = (store.armedRot + bb.rot) % 4;
      if (r.ok) {
        return { kind: 'part', component: a.id, origin: [hit.x, hit.y], turns, anchor: hit, state: r.warning ? 'warn' : 'ok', note: r.warning ?? undefined };
      }
      if (mount === 'breadboard') return { kind: 'part', component: a.id, origin: [hit.x, hit.y], turns, state: 'bad', note: r.error ?? undefined };
    }
    if (mount === 'breadboard') return { kind: 'part', component: a.id, origin: [wx, wy], turns: store.armedRot, state: 'bad', note: 'Drop onto breadboard holes' };
    // On the ground: body centred on the cursor, pin 0 snapped to the 2.54 mm grid.
    const o = store.groundOrigin(a.id, wx, wy, store.armedRot) ?? [wx, wy];
    const fits = store.groundFree(a.id, o[0], o[1], store.armedRot);
    return { kind: 'part', component: a.id, origin: o, turns: store.armedRot, ground: true, state: fits ? 'ok' : 'bad', note: fits ? undefined : 'No room here' };
  });

  async function placeArmed() {
    const g = ghost;
    const a = store.armed;
    if (!g || !a || a.kind === 'wire') return;
    if (g.kind === 'bb' && g.bb) {
      if (store.addBB(g.bb.preset, g.bb.x, g.bb.y, g.bb.rot) !== null) store.armed = null;
    } else if (g.kind === 'part') {
      if (g.ground && g.origin && g.state !== 'bad') store.addGroundPart(a.id, g.origin[0], g.origin[1], store.armedRot);
      else if (g.anchor && g.state !== 'bad') await store.addPart(a.id, g.anchor.bb, g.anchor.hole, store.armedRot);
      else store.toast(g.note ? `${g.note}.` : 'Drop onto breadboard holes.', 'warn');
    }
  }

  // ---- pointer interaction ----
  type Drag =
    | { kind: 'pan' }
    | { kind: 'wend'; id: string; which: 'a' | 'b'; ctx: { done: boolean } }
    | { kind: 'wmid'; id: string; axis: 'x' | 'y'; ctx: { done: boolean } }
    | { kind: 'wvia'; id: string; index: number; ctx: { done: boolean } }
    | { kind: 'wseg'; id: string; index: number; base: Pt[]; auto: boolean; ctx: { done: boolean } }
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
    if ((e.target as HTMLElement).closest('.zoom, .wirepicker, .inputbar')) return;
    el.setPointerCapture(e.pointerId);
    const p = local(e);
    pointers.set(e.pointerId, p);
    mouse = p;
    altDown = e.altKey;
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
      if (drawing) cancelDrawing();
      else store.armed = null;
      return;
    }
    const [wx, wy] = toWorld(view, p[0], p[1]);
    if (e.button === 0 && wireMode) {
      const t = wireTarget(wx, wy);
      if (drawing) {
        if (t) finishDrawing(t);
        else drawing = { ...drawing, via: [...drawing.via, snap([wx, wy], e.altKey)] };
      } else if (t) {
        drawing = { from: t, via: [], dragged: false };
        wireHover = t;
      } else {
        drag = { kind: 'pan' };
        dragging = true;
      }
      return;
    }
    if (e.button === 0 && store.armed) {
      void placeArmed();
      return;
    }
    const wh = e.button === 0 ? handleHit(wx, wy) : null;
    if (wh) {
      drag = wh;
      return;
    }
    const wid = e.button === 0 ? wirePick(wx, wy) : null;
    if (wid) {
      store.selection = { kind: 'wire', id: wid };
      const sh = handleHit(wx, wy);
      drag = sh?.kind === 'wseg' ? sh : null;
      return;
    }
    const hit = e.button === 0 ? pick(wx, wy) : null;
    if (hit?.kind === 'part') {
      // Generic part gestures: the part module's input descriptors decide what a grab does.
      const part = store.partById(hit.id)!;
      const pdef = store.defs[part.component];
      const g = store.geom(part);
      const inp = pdef && g ? pickInput(registry.meta(pdef).inputs, g.centre, wx, wy, sim.running) : null;
      if (inp) {
        store.selection = hit;
        const v = sim.inputs[hit.id]?.[inp.name] ?? inp.default;
        if (inp.gesture === 'press') {
          held = { id: hit.id, input: inp };
          sim.setInput(hit.id, inp.name, inp.max);
        } else if (inp.gesture === 'toggle' || inp.gesture === 'step') {
          sim.setInput(hit.id, inp.name, clickValue(inp, v));
        } else inputDrag = { id: hit.id, input: inp, from: p, v };
        return;
      }
    }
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
    altDown = e.altKey;
    if (prev) pointers.set(e.pointerId, p);
    const [wx, wy] = toWorld(view, p[0], p[1]);
    if (prev && pointers.size === 2) {
      const [a, b] = [...pointers.values()];
      const d = Math.hypot(a[0] - b[0], a[1] - b[1]);
      if (pinchDist > 0) view = zoomAt(view, (a[0] + b[0]) / 2, (a[1] + b[1]) / 2, d / pinchDist);
      pinchDist = d;
      return;
    }
    if (wireMode || drawing || drag?.kind === 'wend') {
      wireHover = wireTarget(wx, wy);
      if (drawing && !drawing.dragged && Math.hypot(p[0] - downAt[0], p[1] - downAt[1]) > 4) drawing = { ...drawing, dragged: true };
    } else wireHover = null;
    if (prev && inputDrag) {
      sim.setInput(inputDrag.id, inputDrag.input.name, dragValue(inputDrag.input, inputDrag.v, p[0] - inputDrag.from[0], p[1] - inputDrag.from[1]));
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
    if (d.kind === 'wend') {
      if (wireHover) store.moveWireEnd(d.id, d.which, wireHover.end, d.ctx);
    } else if (d.kind === 'wmid') {
      store.setWireMid(d.id, d.axis, altDown ? (d.axis === 'x' ? wx : wy) : snapAxis(d.axis === 'x' ? wx : wy, d.axis === 'x' ? lineX : lineY), d.ctx);
    } else if (d.kind === 'wseg') {
      setWireSegment(d, wx, wy, altDown);
    } else if (d.kind === 'wvia') {
      const w = store.wireById(d.id);
      if (w) store.setWireVia(d.id, w.via.map((q, i) => (i === d.index ? snap([wx, wy]) : q)), d.ctx);
    } else if (d.kind === 'part') {
      const [tx, ty] = [wx + d.grab[0], wy + d.grab[1]];
      if (store.dragPart(d.id, tx, ty, d.ctx)) dragBad = null;
      else {
        const dp = store.partById(d.id);
        dragBad = mountOf(store.defs[dp?.component ?? '']) === 'breadboard' ? [tx, ty] : [snapGround(tx), snapGround(ty)];
      }
    } else {
      const x = d.origin[0] + Math.round((wx - d.start[0]) / PITCH);
      const y = d.origin[1] + Math.round((wy - d.start[1]) / PITCH);
      store.poseBB(d.id, x, y, undefined, d.ctx);
    }
  }

  function updateHover(wx: number, wy: number) {
    const sh = !store.armed && !drawing ? handleHit(wx, wy) : null;
    const sc = sh?.kind === 'wseg' ? (segmentMoveAxis(sh.base, sh.index) === 'x' ? 'ew-resize' : 'ns-resize') : sh?.kind === 'wmid' ? (sh.axis === 'x' ? 'ew-resize' : 'ns-resize') : null;
    if (sc !== segCursor) segCursor = sc;
    const r = pinHitRadius(view.k);
    const pp = store.armed ? null : partPinAt(wx, wy, r);
    hoverPin = pp ? { part: pp.part, pin: pp.name } : null;
    hover = pp || store.armed ? null : hitTest(pins, wx, wy, r);
  }

  let held: { id: string; input: InputDef } | null = null;
  let inputDrag: { id: string; input: InputDef; from: [number, number]; v: number } | null = $state(null);
  function onup(e: PointerEvent) {
    pointers.delete(e.pointerId);
    inputDrag = null;
    if (held) {
      sim.setInput(held.id, held.input.name, held.input.min);
      held = null;
    }
    if (drawing?.dragged) {
      // Drag creation: released on a pin or hole connects, released elsewhere cancels.
      const [wx, wy] = toWorld(view, ...local(e));
      const t = wireTarget(wx, wy);
      if (t) finishDrawing(t);
      else cancelDrawing();
    }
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
      wireHover = null;
      hover = null;
      hoverPin = null;
    }
  }

  // ---- keyboard ----
  function onkey(e: KeyboardEvent) {
    if (isTypingTarget(e.target)) return;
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
    } else if (k === 'w' && isPlainKey(e) && !e.repeat && !e.isComposing) {
      // Same as clicking Wire in the Components panel; pressing it again disarms.
      // Auto-repeat (held key) is ignored so holding W does not flicker wire mode.
      e.preventDefault();
      if (drawing) cancelDrawing();
      store.armed = store.armed?.kind === 'wire' ? null : { kind: 'wire' };
      store.armedRot = 0;
    } else if (k === 'r') {
      e.preventDefault();
      if (store.armed) store.armedRot = (store.armedRot + 1) % 4;
      else store.rotateSelected();
    } else if (e.key === 'Delete' || e.key === 'Backspace') {
      e.preventDefault();
      store.deleteSelected();
    } else if (e.key === 'Escape') {
      if (drawing) {
        cancelDrawing();
        return;
      }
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
    return { title: `${p.id}: ${ROLE[pin.name] ?? `pin ${pin.name}`}`, detail: pin.hole ? `${def.display_name} in hole ${pin.hole}` : `${def.display_name}, free-standing` };
  });
  // Inspector bar: the selected part's adjustable inputs (drag, step and toggle gestures).
  const selInputs = $derived.by(() => {
    if (store.selection?.kind !== 'part') return null;
    const id = store.selection.id as string;
    const def = store.defs[store.partById(id)?.component ?? ''];
    const list = (def ? registry.meta(def).inputs : undefined)?.filter((i) => i.gesture !== 'press') ?? [];
    return list.length ? { id, list } : null;
  });
  const inputOf = (id: string, i: InputDef) => sim.inputs[id]?.[i.name] ?? i.default;
  const hoverLevel = $derived(hover && data ? sim.pinLevel(hover.name, data.id) : null);
  const hoverPinOf = (id: string) => (hoverPin?.part === id ? hoverPin.pin : null);
  const ghostDef = $derived(ghost?.kind === 'part' && ghost.component ? store.defs[ghost.component] : null);
</script>

<main
  class="canvas"
  class:dragging
  class:armed={!!store.armed}
  data-testid="canvas"
  style:cursor={segCursor && !dragging ? segCursor : undefined}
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
  ondblclick={ondblclick}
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
      </defs>
      <rect
        x={-view.x / view.k - pitch}
        y={-view.y / view.k - pitch}
        width={w / view.k + 2 * pitch}
        height={h / view.k + 2 * pitch}
        fill="url(#grid)"
      />
      {#if data}
        <BoardArt {data} {pins} k={view.k} leds={leds ?? sim.boardLeds} {hover} />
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
            <PartArt id={p.id} {def} origin={g.origin} turns={g.turns} props={p.props}  inputs={sim.inputs[p.id]} outputs={mergeOutputs(sim.partOutputs, p.id, sim.brightness[p.id], !!store.lit[p.id])} hotPin={hoverPinOf(p.id)} free={!!p.ground} />
          {/if}
        {/each}

        {#each store.wires as w (w.id)}
          {@const path = store.wirePath(w)}
          {#if path}
            <WireArt id={w.id} {path} color={w.color} selected={sel?.kind === 'wire' && sel.id === w.id} />
          {/if}
        {/each}
        <ProbeLayer {store} k={view.k} />
        {#if drawing && drawPath && drawPath.length > 1}
          <WireArt ghost path={drawPath} color={defaultColor(drawing.from.end, wireHover?.end ?? drawing.from.end, store.wires.length)} />
        {/if}

        {#if handles}
          <g class="handles" data-testid="wire-handles">
            {#each [handles.a, handles.b] as p, i}
              <circle cx={p[0]} cy={p[1]} r="1.55" class="hnd-end" data-testid={i ? 'wire-end-b' : 'wire-end-a'} />
            {/each}
            {#if handles.bend}
              <circle cx={handles.bend.x} cy={handles.bend.y} r="1.05" class="hnd" data-testid="wire-bend" />
              <circle cx={handles.bend.x} cy={handles.bend.y} r="0.32" class="hnd-dot" />
            {/if}
            {#each handles.via as p}
              <rect x={p[0] - 0.9} y={p[1] - 0.9} width="1.8" height="1.8" rx="0.3" class="hnd" data-testid="wire-via" />
            {/each}
          </g>
        {/if}

        {#if wireHover}
          <circle cx={wireHover.x} cy={wireHover.y} r="1.7" class="snap" data-testid="wire-snap" />
        {/if}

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

  {#if wireHover && (wireMode || drawing)}
    <div class="tip" style:left="{place(wireTipSize, [14, 16]).left}px" style:top="{place(wireTipSize, [14, 16]).top}px" bind:clientWidth={wireTipSize.w} bind:clientHeight={wireTipSize.h} data-testid="wire-tip">
      <b>{wireHover.title}</b>
      {#if wireHover.detail}<span>{wireHover.detail}</span>{/if}
    </div>
  {:else if hover}
    <div class="tip" style:left="{place(pinTipSize, [14, 16]).left}px" style:top="{place(pinTipSize, [14, 16]).top}px" bind:clientWidth={pinTipSize.w} bind:clientHeight={pinTipSize.h} data-testid="pin-tip">
      <b>{hover.title}</b>
      {#if hover.detail}<span>{hover.detail}</span>{/if}
      {#if hoverLevel}<span class="lvl" data-testid="pin-level">{hoverLevel}</span>{/if}
    </div>
  {:else if partTip}
    <div class="tip" style:left="{place(partTipSize, [14, 16]).left}px" style:top="{place(partTipSize, [14, 16]).top}px" bind:clientWidth={partTipSize.w} bind:clientHeight={partTipSize.h} data-testid="part-tip">
      <b>{partTip.title}</b>
      <span>{partTip.detail}</span>
    </div>
  {/if}
  {#if selInputs}
    <div class="inputbar" data-testid="input-bar">
      <span>{selInputs.id}</span>
      {#each selInputs.list as i (i.name)}
        {#if i.gesture === 'toggle'}
          <input type="checkbox" checked={inputOf(selInputs.id, i) >= (i.min + i.max) / 2} onchange={(e) => sim.setInput(selInputs.id, i.name, e.currentTarget.checked ? i.max : i.min)} aria-label={i.label} data-testid="input-toggle" data-input={i.name} />
        {:else}
          <input type="range" min={i.min} max={i.max} step={i.step ?? (i.max - i.min) / 100} value={inputOf(selInputs.id, i)} oninput={(e) => sim.setInput(selInputs.id, i.name, clampInput(i, +e.currentTarget.value))} aria-label={i.label} data-testid="input-slider" data-input={i.name} />
        {/if}
        <b data-testid="input-value" data-input={i.name}>{formatInput(i, inputOf(selInputs.id, i))}</b>
      {/each}
    </div>
  {/if}
  {#if inputDrag}
    <div class="tip" style:left="{mouse[0] + 14}px" style:top="{mouse[1] + 16}px" data-testid="input-tip"><b>{inputDrag.id}</b><span>{formatInput(inputDrag.input, inputOf(inputDrag.id, inputDrag.input))}</span></div>
  {/if}
  {#if ghost && ghost.note && ghost.state !== 'ok'}
    <div class="tip {ghost.state}" style:left="{place(ghostTipSize, [16, 18]).left}px" style:top="{place(ghostTipSize, [16, 18]).top}px" bind:clientWidth={ghostTipSize.w} bind:clientHeight={ghostTipSize.h} data-testid="ghost-note">
      <span>{ghost.note}</span>
    </div>
  {/if}

  {#if selWire && pickerAt}
    <div class="wirepicker" data-testid="wire-picker" style:left="{pickerAt.left}px" style:top="{pickerAt.top}px" bind:clientWidth={wirePickSize.w} bind:clientHeight={wirePickSize.h}>
      {#each WIRE_COLORS as c}
        <button
          class="sw"
          class:on={selWire.color === c.name}
          style:background={c.hex}
          title={c.label}
          aria-label="{c.label} wire"
          data-testid="wire-color-{c.name}"
          onclick={() => store.setWireColor(selWire.id, c.name)}
        ></button>
      {/each}
    </div>
  {/if}

  {#if inspPart && inspAt && (inspKind === 'resistor' || inspKind === 'led')}
    <div class="wirepicker partpicker" data-testid="part-inspector" style:left="{inspAt.x}px" style:top="{inspAt.y - 44}px">
      {#if inspKind === 'resistor'}
        <select
          aria-label="Resistance"
          data-testid="part-resistance"
          value={selOhms}
          onchange={(e) => store.setPartProps(inspPart.id, { resistance_ohm: Number(e.currentTarget.value) })}
        >
          {#each ohmChoices as v}<option value={v}>{fmtOhm(v)} &#937;</option>{/each}
        </select>
      {:else}
        {#each LED_COLORS as c}
          <button
            class="sw"
            class:on={selLedColor === c}
            style:background={LED_HEX[c]}
            title={c}
            aria-label="{c} LED"
            data-testid="led-color-{c}"
            onclick={() => store.setPartProps(inspPart.id, { color: c })}
          ></button>
        {/each}
      {/if}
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
  .hnd-end {
    fill: var(--accent);
    fill-opacity: 0.12;
    stroke: var(--accent);
    stroke-width: 0.28;
  }
  .hnd,
  .hnd-dot {
    fill: #fff;
    stroke: var(--accent);
    stroke-width: 0.3;
  }
  .hnd-dot {
    fill: var(--accent);
    stroke: none;
  }
  .snap {
    fill: var(--accent);
    fill-opacity: 0.22;
    stroke: var(--accent);
    stroke-width: 0.3;
    pointer-events: none;
  }
  .wirepicker {
    position: absolute;
    display: flex;
    gap: 5px;
    padding: 5px 7px;
    border-radius: var(--radius-pill);
    background: var(--surface);
    box-shadow: var(--shadow-pop);
  }
  .partpicker {
    transform: translateX(-50%);
  }
  .partpicker select {
    font: inherit;
    font-size: 12px;
    background: var(--field);
    color: var(--text);
    border: 0;
    border-radius: var(--radius-sm);
    padding: 2px 4px;
  }
  .sw {
    width: 16px;
    height: 16px;
    border-radius: 50%;
    border: 1px solid rgba(0, 0, 0, 0.3);
    padding: 0;
  }
:global([data-theme='dark']) .sw {
    border-color: rgba(255, 255, 255, 0.45);
  }
  .sw.on {
    outline: var(--focus-w) solid var(--accent);
    outline-offset: var(--focus-gap);
  }
  .tip {
    position: absolute;
    pointer-events: none;
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 7px 10px;
    border-radius: var(--radius-md);
    background: var(--surface);
    box-shadow: var(--shadow-pop);
    font-size: 12.5px;
    color: var(--text);
    white-space: nowrap;
    max-width: 360px;
  }
  .tip.warn {
    box-shadow: var(--shadow-pop), inset 2px 0 0 var(--warn);
  }
  .tip.bad {
    box-shadow: var(--shadow-pop), inset 2px 0 0 var(--danger);
  }
  .tip span {
    color: var(--text-2);
    font-size: 11.5px;
  }
  .inputbar {
    position: absolute;
    left: 50%;
    bottom: 14px;
    transform: translateX(-50%);
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 7px 12px;
    border-radius: var(--radius-lg);
    background: var(--surface);
    box-shadow: var(--shadow-pop);
    font-size: 12px;
    color: var(--text-2);
  }
  .inputbar b {
    color: var(--accent);
    min-width: 84px;
  }
  .tip .lvl {
    color: var(--accent);
    font-weight: 700;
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
    box-shadow: var(--shadow-pop);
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
