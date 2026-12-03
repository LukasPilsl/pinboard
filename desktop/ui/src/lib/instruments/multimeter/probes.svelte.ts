// Multimeter probes: two markers (red +, black -) attached to circuit nodes. A probe stores the wire
// end it sits on (board pin / hole / part pin), so it follows that node when the board or parts move.
// The engine is queried (`sim_probe_set`) only while the flyout is open and probes are placed.
// The oscilloscope reuses the store for its two channel tips (`ch1`, `ch2`): `owner` says whose
// markers the canvas overlay shows, and `listener` replaces the multimeter's `sim_probe_set` push.
import { simProbeSet } from '../../api';
import type { WireEnd } from '../../circuit/types';
import type { Target } from '../../circuit/wires';
import { getProbeHost } from './host';
import { probeKey, probeNode } from './measure';

export type Which = 'plus' | 'minus' | 'ch1' | 'ch2';
export type Owner = 'multimeter' | 'oscilloscope';
/** The instrument a probe belongs to. */
export const ownerOf = (w: Which): Owner => (w === 'plus' || w === 'minus' ? 'multimeter' : 'oscilloscope');
export interface Placed {
  end: WireEnd;
  /** Node name for tooltips, e.g. `D13`, `Hole a5`, `r1: a`. */
  title: string;
  detail: string;
}
export interface ProbeDrag {
  which: Which;
  x: number;
  y: number;
  /** Snap target under the pointer while over the canvas. */
  hover: Target | null;
}

class ProbeStore {
  plus = $state<Placed | null>(null);
  minus = $state<Placed | null>(null);
  ch1 = $state<Placed | null>(null);
  ch2 = $state<Placed | null>(null);
  /** True only while an instrument's flyout is open. */
  active = $state(false);
  /** Whose probes the overlay shows and whose engine feed `place` / `remove` drive. */
  owner = $state<Owner>('multimeter');
  /** Called after a probe of a non-multimeter owner was placed or removed while active. */
  listener: (() => void) | null = null;
  drag = $state<ProbeDrag | null>(null);
  /** The flyout's screen rect, so dropping a probe back on it removes the probe. */
  panelRect: (() => { left: number; top: number; right: number; bottom: number } | null) | null = null;

  get = (w: Which): Placed | null => (w === 'plus' ? this.plus : w === 'minus' ? this.minus : w === 'ch1' ? this.ch1 : this.ch2);
  private set(w: Which, v: Placed | null) {
    if (w === 'plus') this.plus = v;
    else if (w === 'minus') this.minus = v;
    else if (w === 'ch1') this.ch1 = v;
    else this.ch2 = v;
  }

  /** Nodes to report: empty while closed (zero engine overhead), else the placed probes, deduplicated. */
  requests(): { key: string; node: unknown }[] {
    if (!this.active || this.owner !== 'multimeter') return [];
    const m = new Map<string, unknown>();
    for (const p of [this.plus, this.minus]) if (p) m.set(probeKey(p.end), probeNode(p.end));
    return [...m].map(([key, node]) => ({ key, node }));
  }
  private push() {
    void simProbeSet(this.requests()).catch(() => {});
  }
  /** The active instrument's probes changed: feed its engine request. */
  private changed() {
    if (this.owner === 'multimeter') this.push();
    else this.listener?.();
  }

  /** Flyout opened / closed. Closing hides the overlays and sends an empty list; probes are kept
   *  (reopening restores their last positions). */
  setActive(on: boolean, owner: Owner = 'multimeter') {
    this.owner = owner;
    this.active = on;
    if (!on) this.drag = null;
    this.changed();
  }

  place(w: Which, t: Pick<Target, 'end' | 'title' | 'detail'>) {
    this.set(w, { end: t.end, title: t.title, detail: t.detail });
    if (this.active && ownerOf(w) === this.owner) this.changed();
  }
  remove(w: Which) {
    if (!this.get(w)) return;
    this.set(w, null);
    if (this.active && ownerOf(w) === this.owner) this.changed();
  }
  clear(owner: Owner = 'multimeter') {
    if (owner === 'multimeter') {
      this.plus = null;
      this.minus = null;
    } else {
      this.ch1 = null;
      this.ch2 = null;
    }
    if (this.active && owner === this.owner) this.changed();
  }

  // ---- dragging (from a tray chip or from a marker on the canvas) ----
  startDrag(which: Which, x: number, y: number) {
    this.drag = { which, x, y, hover: this.targetAt(x, y) };
  }
  moveDrag(x: number, y: number) {
    if (this.drag) this.drag = { ...this.drag, x, y, hover: this.targetAt(x, y) };
  }
  /** Drop: on the flyout removes the probe, on a snap target moves it there, anywhere else leaves it
   *  as it was (tray or old node). */
  endDrag(x: number, y: number) {
    const d = this.drag;
    this.drag = null;
    if (!d) return;
    if (this.overPanel(x, y)) this.remove(d.which);
    else {
      const t = this.targetAt(x, y);
      if (t) this.place(d.which, t);
    }
  }
  cancelDrag() {
    this.drag = null;
  }

  private overPanel(x: number, y: number) {
    const r = this.panelRect?.();
    return !!r && x >= r.left && x <= r.right && y >= r.top && y <= r.bottom;
  }
  private targetAt(x: number, y: number): Target | null {
    if (this.overPanel(x, y)) return null;
    const h = getProbeHost();
    return h && h.contains(x, y) ? h.targetAt(x, y) : null;
  }
}

export const probes = new ProbeStore();
