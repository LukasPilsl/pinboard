// Multimeter probes: two markers (red +, black -) attached to circuit nodes. A probe stores the wire
// end it sits on (board pin / hole / part pin), so it follows that node when the board or parts move.
// The engine is queried (`sim_probe_set`) only while the flyout is open and probes are placed.
import { simProbeSet } from '../../api';
import type { WireEnd } from '../../circuit/types';
import type { Target } from '../../circuit/wires';
import { getProbeHost } from './host';
import { probeKey, probeNode } from './measure';

export type Which = 'plus' | 'minus';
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
  /** True only while the multimeter flyout is open. */
  active = $state(false);
  drag = $state<ProbeDrag | null>(null);
  /** The flyout's screen rect, so dropping a probe back on it removes the probe. */
  panelRect: (() => { left: number; top: number; right: number; bottom: number } | null) | null = null;

  get = (w: Which) => (w === 'plus' ? this.plus : this.minus);
  private set(w: Which, v: Placed | null) {
    if (w === 'plus') this.plus = v;
    else this.minus = v;
  }

  /** Nodes to report: empty while closed (zero engine overhead), else the placed probes, deduplicated. */
  requests(): { key: string; node: unknown }[] {
    if (!this.active) return [];
    const m = new Map<string, unknown>();
    for (const p of [this.plus, this.minus]) if (p) m.set(probeKey(p.end), probeNode(p.end));
    return [...m].map(([key, node]) => ({ key, node }));
  }
  private push() {
    void simProbeSet(this.requests()).catch(() => {});
  }

  /** Flyout opened / closed. Closing hides the overlays and sends an empty list; probes are kept
   *  (reopening restores their last positions). */
  setActive(on: boolean) {
    this.active = on;
    if (!on) this.drag = null;
    this.push();
  }

  place(w: Which, t: Pick<Target, 'end' | 'title' | 'detail'>) {
    this.set(w, { end: t.end, title: t.title, detail: t.detail });
    if (this.active) this.push();
  }
  remove(w: Which) {
    if (!this.get(w)) return;
    this.set(w, null);
    if (this.active) this.push();
  }
  clear() {
    this.plus = null;
    this.minus = null;
    if (this.active) this.push();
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
