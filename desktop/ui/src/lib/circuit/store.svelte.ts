// Circuit editing state: breadboards, parts, selection, armed tool and a snapshot undo stack.
// Geometry lives in geometry.ts (pure, unit-tested); backend checks come through api.ts.
import { circuitCheck, componentLibrary, breadboardLayout, breadboardPresets, placementCheck, type TemplateCircuit } from '../api';
import {
  bbFits,
  boardRect,
  checkPlacement,
  freeSpot,
  holeAtCell,
  holeById,
  holeWorld,
  legOffsets,
  partGeom,
  rotatedBB,
  type Layouts,
  type PartGeom,
  type Rect,
} from './geometry';
import type { BB, CheckResult, ComponentDef, Diagnostic, Part, PresetInfo, Wire, WireColorName, WireEnd } from './types';
import { defaultColor, endNode, routeWire, sameEnd, toProject, type Pt } from './wires';
import type { Pin } from '../components/canvas/pins';

export type Armed = { kind: 'part'; id: string } | { kind: 'bb'; id: string } | { kind: 'wire' } | null;
export type Selection = { kind: 'part' | 'bb' | 'wire'; id: string | number } | null;
interface Snap {
  bbs: BB[];
  parts: Part[];
  wires: Wire[];
}
export interface Toast {
  id: number;
  kind: 'info' | 'warn' | 'error';
  text: string;
}

const clone = <T>(v: T): T => JSON.parse(JSON.stringify(v));

export class CircuitStore {
  bbs = $state<BB[]>([]);
  parts = $state<Part[]>([]);
  wires = $state<Wire[]>([]);
  /** Header pins of the open board in world mm (set by the canvas). */
  boardPins = $state<Pin[]>([]);
  selection = $state<Selection>(null);
  armed = $state<Armed>(null);
  armedRot = $state(0);
  /** True while a part is dragged out of the panel (pointer is down). */
  panelDrag = $state(false);
  layouts = $state<Layouts>({});
  defs = $state<Record<string, ComponentDef>>({});
  presets = $state<PresetInfo[]>([]);
  toasts = $state<Toast[]>([]);
  /** Last Check result; holes to highlight come from its diagnostics. */
  result = $state<CheckResult | null>(null);
  ready = $state(false);
  /** Last circuit pushed to the simulation (debounced) and its build error, if any. */
  synced = $state<{ n: number; project: unknown }>({ n: 0, project: null });
  simError = $state<string | null>(null);
  /** Lit state per part id (set by the simulation later). */
  lit = $state<Record<string, boolean>>({});

  board = 'uno';
  boardRect: Rect = { x0: 0, y0: 0, x1: 0, y1: 0 };

  private undoStack = $state<Snap[]>([]);
  private redoStack = $state<Snap[]>([]);
  private toastId = 0;

  canUndo = $derived(this.undoStack.length > 0);
  canRedo = $derived(this.redoStack.length > 0);
  /** Hole ids per breadboard to ring in red (from the last check or a placement warning). */
  highlight = $derived.by(() => {
    const m = new Map<number, Set<string>>();
    for (const d of this.result?.diagnostics ?? []) {
      if (d.breadboard === null || !d.holes.length) continue;
      m.set(d.breadboard, new Set([...(m.get(d.breadboard) ?? []), ...d.holes]));
    }
    return m;
  });

  async init(board: string, widthMm: number, heightMm: number) {
    this.board = board;
    this.boardRect = boardRect(widthMm, heightMm);
    const [presets, defs] = await Promise.all([breadboardPresets(), componentLibrary()]);
    const layouts: Layouts = {};
    await Promise.all(presets.map(async (p) => (layouts[p.id] = await breadboardLayout(p.id))));
    this.presets = presets;
    this.defs = Object.fromEntries(defs.map((d) => [d.name, d]));
    this.layouts = layouts;
    this.ready = true;
  }

  // ---- toasts ----
  toast(text: string, kind: Toast['kind'] = 'info', ms = 4200) {
    const id = ++this.toastId;
    this.toasts = [...this.toasts.slice(-3), { id, kind, text }];
    setTimeout(() => this.dismiss(id), ms);
  }
  dismiss(id: number) {
    this.toasts = this.toasts.filter((t) => t.id !== id);
  }

  // ---- history ----
  private snap(): Snap {
    return { bbs: clone(this.bbs), parts: clone(this.parts), wires: clone(this.wires) };
  }
  /** Call before every mutation (once per user action). */
  checkpoint() {
    this.undoStack = [...this.undoStack.slice(-99), this.snap()];
    this.redoStack = [];
    this.result = null;
  }
  undo() {
    const s = this.undoStack.at(-1);
    if (!s) return;
    this.redoStack = [...this.redoStack, this.snap()];
    this.undoStack = this.undoStack.slice(0, -1);
    this.restore(s);
  }
  redo() {
    const s = this.redoStack.at(-1);
    if (!s) return;
    this.undoStack = [...this.undoStack, this.snap()];
    this.redoStack = this.redoStack.slice(0, -1);
    this.restore(s);
  }
  private restore(s: Snap) {
    this.bbs = s.bbs;
    this.parts = s.parts;
    this.wires = s.wires;
    this.result = null;
    if (this.selection && !this.exists(this.selection)) this.selection = null;
  }
  private exists(s: NonNullable<Selection>) {
    if (s.kind === 'wire') return this.wires.some((w) => w.id === s.id);
    return s.kind === 'bb' ? this.bbs.some((b) => b.id === s.id) : this.parts.some((p) => p.id === s.id);
  }

  // ---- queries ----
  geom(p: Part): PartGeom | null {
    const def = this.defs[p.component];
    return def ? partGeom(p, def, this.bbs, this.layouts) : null;
  }
  /** Holes used by parts of breadboard `bb`, except `ignore`. */
  occupied(bb: number, ignore?: string): Set<string> {
    const s = new Set<string>();
    for (const p of this.parts) {
      if (p.bb !== bb || p.id === ignore) continue;
      const g = this.geom(p);
      g?.pins.forEach((x) => s.add(x.hole));
    }
    return s;
  }
  /** World mm of a hole (for wires and tests), or null. */
  holeMm(bb: number, hole: string): [number, number] | null {
    const b = this.bbById(bb);
    const l = b && this.layouts[b.preset];
    const h = l && holeById(l, hole);
    return b && l && h ? holeWorld(b, l, h) : null;
  }
  /** World mm of a board header pin, or null. */
  boardPinMm(name: string, slot?: string): [number, number] | null {
    const p = this.boardPins.find((x) => (slot ? x.id === slot : x.name === name));
    return p ? [p.x, p.y] : null;
  }
  /** World mm of a wire end, or null when its target is gone. */
  endMm(e: WireEnd): Pt | null {
    if (e.kind === 'board') return this.boardPinMm(e.pin, e.slot);
    if (e.kind === 'hole') return this.holeMm(e.bb, e.hole);
    const p = this.partById(e.part);
    const pin = p && this.geom(p)?.pins.find((x) => x.name === e.pin);
    return pin ? [pin.x, pin.y] : null;
  }
  /** Routed polyline of a wire (all segments horizontal or vertical), or null when an end is missing. */
  wirePath(w: Wire): Pt[] | null {
    const a = this.endMm(w.a);
    const b = this.endMm(w.b);
    return a && b ? routeWire(a, b, w) : null;
  }
  wireById = (id: string) => this.wires.find((w) => w.id === id);
  bbById = (id: number) => this.bbs.find((b) => b.id === id);
  partById = (id: string) => this.parts.find((p) => p.id === id);

  // ---- breadboards ----
  addBB(preset: string, x: number, y: number, rot = 0): number | null {
    const id = this.bbs.reduce((m, b) => Math.max(m, b.id + 1), 0);
    const bb: BB = { id, preset, x, y, rot };
    if (!bbFits(bb, this.layouts, this.bbs, this.boardRect)) {
      this.toast('Breadboards cannot overlap the board or each other.', 'warn');
      return null;
    }
    this.checkpoint();
    this.bbs = [...this.bbs, bb];
    this.selection = { kind: 'bb', id };
    return id;
  }
  addBBFree(preset: string) {
    const [x, y] = freeSpot(preset, 0, this.layouts, this.bbs, this.boardRect);
    return this.addBB(preset, x, y);
  }
  /** Move a breadboard (no checkpoint: the caller took one at drag start). */
  poseBB(id: number, x: number, y: number, rot?: number, ctx?: { done: boolean }): boolean {
    const cur = this.bbById(id);
    if (!cur) return false;
    const next = { ...cur, x, y, rot: rot ?? cur.rot };
    if (!bbFits(next, this.layouts, this.bbs, this.boardRect, id)) return false;
    if (next.x === cur.x && next.y === cur.y && next.rot === cur.rot) return true;
    this.cp(ctx);
    this.bbs = this.bbs.map((b) => (b.id === id ? next : b));
    return true;
  }
  /** One undo entry per drag: the first real change takes the checkpoint. */
  private cp(ctx?: { done: boolean }) {
    if (ctx?.done) return;
    this.checkpoint();
    if (ctx) ctx.done = true;
  }

  // ---- parts ----
  uniqueId(component: string) {
    let n = 1;
    while (this.parts.some((p) => p.id === `${component}${n}`)) n++;
    return `${component}${n}`;
  }
  /** Place a part at `anchor` of breadboard `bb`. Warnings (shared strip) come back from the backend check. */
  async addPart(component: string, bb: number, anchor: string, rot: number): Promise<Part | null> {
    const b = this.bbById(bb);
    const def = this.defs[component];
    if (!b || !def) return null;
    const local = checkPlacement(this.layouts[b.preset], def, anchor, rot, this.occupied(bb));
    if (!local.ok) {
      this.toast(`Cannot place ${def.display_name}: ${local.error}.`, 'warn');
      return null;
    }
    const part: Part = { id: this.uniqueId(component), component, bb, hole: anchor, rot, props: {} };
    this.checkpoint();
    this.parts = [...this.parts, part];
    this.selection = { kind: 'part', id: part.id };
    // The backend check is authoritative for the warning text and the strip to highlight.
    const r = await placementCheck({
      preset: b.preset,
      component,
      anchor,
      rotation: rot,
      occupied: [...this.occupied(bb, part.id)],
    });
    if (r.warnings.length) {
      this.toast(r.warnings[0].message, 'warn', 6500);
      this.result = { ok: true, diagnostics: r.warnings.map((w) => ({ ...w, breadboard: bb })) };
    }
    return part;
  }
  /** Try to move part `id` to anchor on `bb` (no checkpoint). Returns false when invalid. */
  movePart(id: string, bb: number, anchor: string, ctx?: { done: boolean }): boolean {
    const p = this.partById(id);
    const b = this.bbById(bb);
    const def = p && this.defs[p.component];
    if (!p || !b || !def) return false;
    if (p.bb === bb && p.hole === anchor) return true;
    if (!checkPlacement(this.layouts[b.preset], def, anchor, p.rot, this.occupied(bb, id)).ok) return false;
    this.cp(ctx);
    this.parts = this.parts.map((x) => (x.id === id ? { ...x, bb, hole: anchor } : x));
    return true;
  }
  rotatePart(id: string): boolean {
    const p = this.partById(id);
    const b = p && this.bbById(p.bb);
    const def = p && this.defs[p.component];
    if (!p || !b || !def) return false;
    const rot = (p.rot + 1) % 4;
    // Try the same anchor first, then pivot around the part centre (anchor moves to keep it in place).
    const l = this.layouts[b.preset];
    const occ = this.occupied(p.bb, id);
    const tries = [holeById(l, p.hole)];
    const a = tries[0];
    if (a) {
      const offs = legOffsets(def, p.rot);
      const far = offs[offs.length - 1];
      const nx = legOffsets(def, rot);
      const nfar = nx[nx.length - 1];
      // keep the span centre fixed
      const cx = a.x + far[0] / 2 - nfar[0] / 2;
      const cy = a.y + far[1] / 2 - nfar[1] / 2;
      tries.push(holeAtCell(l, Math.round(cx), Math.round(cy)));
    }
    for (const t of tries) {
      if (t && checkPlacement(l, def, t.id, rot, occ).ok) {
        this.checkpoint();
        this.parts = this.parts.map((x) => (x.id === id ? { ...x, rot, hole: t.id } : x));
        return true;
      }
    }
    this.toast('There is no room to rotate here.', 'warn');
    return false;
  }
  rotateBB(id: number): boolean {
    const b = this.bbById(id);
    if (!b) return false;
    const next = rotatedBB(b, this.layouts[b.preset]);
    if (!bbFits(next, this.layouts, this.bbs, this.boardRect, id)) {
      this.toast('There is no room to rotate the breadboard here.', 'warn');
      return false;
    }
    this.checkpoint();
    this.bbs = this.bbs.map((x) => (x.id === id ? next : x));
    return true;
  }

  // ---- wires ----
  private wireNo = 0;
  /** Connect two ends. Returns the wire or null (same end twice, duplicate). */
  addWire(a: WireEnd, b: WireEnd, via: Pt[] = []): Wire | null {
    if (sameEnd(a, b)) {
      this.toast('A wire needs two different ends.', 'warn');
      return null;
    }
    if (this.wires.some((w) => (sameEnd(w.a, a) && sameEnd(w.b, b)) || (sameEnd(w.a, b) && sameEnd(w.b, a)))) {
      this.toast('These two points are already wired.', 'warn');
      return null;
    }
    let id: string;
    do id = `w${++this.wireNo}`;
    while (this.wires.some((w) => w.id === id));
    const wire: Wire = { id, a, b, color: defaultColor(a, b, this.wires.length), via, mid: null };
    this.checkpoint();
    this.wires = [...this.wires, wire];
    this.selection = { kind: 'wire', id };
    return wire;
  }
  /** Replace the circuit with a template's starter circuit (one undo step). */
  loadTemplateCircuit(c: TemplateCircuit) {
    this.checkpoint();
    const [x, y] = freeSpot(c.preset, 0, this.layouts, [], this.boardRect);
    this.bbs = [{ id: 0, preset: c.preset, x, y, rot: 0 }];
    this.parts = c.parts.map((p) => ({ ...p, bb: 0, props: { ...p.props } }));
    this.wires = c.wires.map((w, i) => ({ id: `w${i + 1}`, a: w.a, b: w.b, color: defaultColor(w.a, w.b, i), via: [], mid: null }));
    this.wireNo = this.wires.length;
    this.selection = null;
  }
  private patchWire(id: string, f: (w: Wire) => Wire, ctx?: { done: boolean }) {
    this.cp(ctx);
    this.wires = this.wires.map((w) => (w.id === id ? f(w) : w));
  }
  /** Re-plug end `which` of wire `id` (no checkpoint when `ctx` is given). */
  moveWireEnd(id: string, which: 'a' | 'b', to: WireEnd, ctx?: { done: boolean }): boolean {
    const w = this.wireById(id);
    if (!w) return false;
    const other = which === 'a' ? w.b : w.a;
    if (sameEnd(other, to)) return false;
    if (sameEnd(w[which], to)) return true;
    this.patchWire(id, (x) => ({ ...x, [which]: to, color: x.colorSet ? x.color : defaultColor(which === 'a' ? to : x.a, which === 'b' ? to : x.b, 0), mid: null }), ctx);
    return true;
  }
  /** Drag the middle segment of an automatic route. */
  setWireMid(id: string, axis: 'x' | 'y', v: number, ctx?: { done: boolean }) {
    this.patchWire(id, (w) => ({ ...w, mid: { axis, v } }), ctx);
  }
  setWireVia(id: string, via: Pt[], ctx?: { done: boolean }) {
    this.patchWire(id, (w) => ({ ...w, via, mid: null }), ctx);
  }
  /** Set a part's resistance or LED colour (one undo step). */
  setPartProps(id: string, patch: Part['props']) {
    this.checkpoint();
    this.parts = this.parts.map((p) => (p.id === id ? { ...p, props: { ...p.props, ...patch } } : p));
  }
  setWireColor(id: string, color: WireColorName) {
    this.checkpoint();
    this.wires = this.wires.map((w) => (w.id === id ? { ...w, color, colorSet: true } : w));
  }
  /** Wires plugged into things that no longer exist go with them. */
  private dropDanglingWires() {
    const n = this.wires.length;
    this.wires = this.wires.filter((w) => this.endMm(w.a) && this.endMm(w.b));
    return n - this.wires.length;
  }

  // ---- selection actions ----
  rotateSelected() {
    const s = this.selection;
    if (!s) return;
    if (s.kind === 'part') this.rotatePart(s.id as string);
    else if (s.kind === 'bb') this.rotateBB(s.id as number);
  }
  deleteSelected() {
    const s = this.selection;
    if (!s) return;
    this.checkpoint();
    if (s.kind === 'wire') this.wires = this.wires.filter((w) => w.id !== s.id);
    else if (s.kind === 'part') this.parts = this.parts.filter((p) => p.id !== s.id);
    else {
      this.parts = this.parts.filter((p) => p.bb !== s.id);
      this.bbs = this.bbs.filter((b) => b.id !== s.id);
    }
    const gone = this.dropDanglingWires();
    if (gone) this.toast(`${gone} attached wire${gone > 1 ? 's' : ''} removed too.`, 'info');
    this.selection = null;
  }
  async duplicateSelected() {
    const s = this.selection;
    if (!s || s.kind === 'wire') return;
    if (s.kind === 'bb') {
      const b = this.bbById(s.id as number);
      if (!b) return;
      const [x, y] = freeSpot(b.preset, b.rot, this.layouts, this.bbs, this.boardRect, [b.x, b.y]);
      this.addBB(b.preset, x, y, b.rot);
      return;
    }
    const p = this.partById(s.id as string);
    const b = p && this.bbById(p.bb);
    const def = p && this.defs[p.component];
    if (!p || !b || !def) return;
    const l = this.layouts[b.preset];
    const a = holeById(l, p.hole);
    if (!a) return;
    const occ = this.occupied(p.bb);
    // Nearest free anchor with no shared-strip warning, scanning outwards from the original.
    const cands = l.holes
      .map((h) => ({ h, d: (h.x - a.x) ** 2 + (h.y - a.y) ** 2 }))
      .filter((c) => c.d > 0)
      .sort((x, y) => x.d - y.d);
    for (const { h } of cands) {
      const r = checkPlacement(l, def, h.id, p.rot, occ);
      if (r.ok && !r.warning) {
        const copy = await this.addPart(p.component, p.bb, h.id, p.rot);
        if (copy) this.parts = this.parts.map((x) => (x.id === copy.id ? { ...x, props: { ...p.props } } : x));
        return;
      }
    }
    this.toast('No free spot to duplicate into.', 'warn');
  }

  /** Engine `Project` JSON for sim_apply_schematic / schematic_save. */
  project() {
    return toProject({ board: this.board, bbs: this.bbs, parts: this.parts, wires: this.wires });
  }

  // ---- check ----
  async check(): Promise<CheckResult> {
    const r = await circuitCheck({
      board: this.board,
      breadboards: this.bbs.map((b) => ({ id: b.id, preset: b.preset, x: b.x, y: b.y, rotation: b.rot })),
      parts: this.parts.map((p) => ({ id: p.id, component: p.component, bb: p.bb, hole: p.hole, rotation: p.rot })),
      wires: this.wires.map((w) => ({ a: endNode(w.a), b: endNode(w.b) })),
    });
    this.result = r;
    const errs = r.diagnostics.filter((d: Diagnostic) => d.severity === 'error');
    if (!r.diagnostics.length) this.toast(this.parts.length ? 'Circuit check passed: no problems found.' : 'Nothing to check yet: place a breadboard and some parts.', 'info');
    else if (errs.length) this.toast(`${errs.length} problem${errs.length > 1 ? 's' : ''} found. ${errs[0].message}`, 'error', 9000);
    else this.toast(r.diagnostics[0].message, 'warn', 7000);
    return r;
  }
}
