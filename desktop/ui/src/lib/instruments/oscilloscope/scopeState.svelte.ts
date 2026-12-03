// Oscilloscope state machine. Acquisition runs only while the fold-out is open AND at least one
// enabled channel has a placed tip: then the engine records those nets (`sim_trace_set`) and this
// store pulls display windows (`sim_trace_pull`) at ~30 Hz. Closing sends an empty list (the engine
// frees its buffers and stops logging) and stops the timer.
import { simTracePull, simTraceSet, type TracePull } from '../../api';
import type { CircuitStore } from '../../circuit/store.svelte';
import { probeNode } from '../multimeter/measure';
import { probes, type Which } from '../multimeter/probes.svelte';
import { findTrigger, stats, timing, type Edge, type Stats, type Steps, type Timing } from './measure';
import { DEFAULT_TIME_DIV, DEFAULT_VOLT_DIV, H_DIVS } from './ranges';
import { SCREEN_W } from './plot';

export type Mode = 'auto' | 'normal' | 'single';
export const CHANNELS: readonly Which[] = ['ch1', 'ch2'];
/** Where the trigger point sits on the screen, as a fraction of the width (one division in). */
export const TRIG_AT = 0.1;
export const POLL_MS = 33;

export interface ChanCfg {
  en: boolean;
  vdiv: number;
  /** Divisions the 0 V line sits above the screen centre. */
  pos: number;
}
export interface Frame {
  /** Simulation time at the left screen edge, and the window width. */
  left: number;
  span: number;
  /** A trigger positioned this frame (false = free-running in Auto). */
  triggered: boolean;
  tTrig: number | null;
  chans: (Steps | null)[];
}
export interface Cache {
  epoch: number;
  tStart: number;
  tEnd: number;
  chans: (Steps | null)[];
}

class Scope {
  /** The fold-out is open. */
  open = $state(false);
  chans = $state<ChanCfg[]>([
    { en: true, vdiv: DEFAULT_VOLT_DIV, pos: -3 },
    { en: true, vdiv: DEFAULT_VOLT_DIV, pos: -3 },
  ]);
  timeDiv = $state(DEFAULT_TIME_DIV);
  src = $state<0 | 1>(0);
  edge = $state<Edge>('rising');
  level = $state(2.5);
  mode = $state<Mode>('auto');
  /** Run / Stop: Stop freezes the display (the engine keeps recording). */
  running = $state(true);
  /** Single: waiting for the first trigger after arming. */
  armed = $state(false);
  frame = $state<Frame | null>(null);
  store: CircuitStore | null = null;

  private cache: Cache | null = null;
  private timer: ReturnType<typeof setInterval> | null = null;
  private pending = false;
  private known: { epoch: number; t: number } | null = null;
  private armT = 0;
  /** Single was just armed: the next pull sets `armT` to the engine's current time. */
  private armFresh = false;
  /** Bumped by anything that invalidates an in-flight pull. */
  private gen = 0;
  private dirty = true;
  private sent = '[]';

  get span() {
    return this.timeDiv * H_DIVS;
  }
  /** Tip of channel `i` is on a node that still exists. */
  placed = (i: number): boolean => {
    const p = probes.get(CHANNELS[i]);
    return !!p && (!this.store || !!this.store.endMm(p.end));
  };
  /** Channels being recorded: enabled and placed. */
  get wanted(): { key: string; node: unknown }[] {
    return CHANNELS.flatMap((w, i) => {
      const p = probes.get(w);
      return this.chans[i].en && p && this.placed(i) ? [{ key: w, node: probeNode(p.end) }] : [];
    });
  }
  get active() {
    return this.open && this.wanted.length > 0;
  }
  get status(): 'stop' | 'armed' | 'trig' | 'auto' | 'wait' | 'idle' {
    if (!this.active) return 'idle';
    if (this.armed) return 'armed';
    if (!this.running) return 'stop';
    if (this.frame?.triggered) return 'trig';
    return this.mode === 'auto' ? 'auto' : 'wait';
  }
  get tEnd() {
    return this.cache?.tEnd ?? 0;
  }
  /** Readouts of the trigger source over the displayed window. */
  get readout(): { src: number; stats: Stats | null; timing: Timing | null } | null {
    const f = this.frame;
    const s = f?.chans[this.src];
    if (!f || !s) return null;
    const right = f.left + f.span;
    return { src: this.src, stats: stats(s, f.left, right), timing: timing(s, f.left, right) };
  }

  // ---- lifecycle ----
  /** Fold-out opened (true) or closed (false). */
  setOpen(on: boolean) {
    this.open = on;
    probes.owner = 'oscilloscope';
    probes.listener = on ? () => this.changed() : null;
    probes.setActive(on, 'oscilloscope');
    if (on) {
      this.gen++;
      this.dirty = true;
      this.timer ??= setInterval(() => void this.tick(), POLL_MS);
    } else {
      if (this.timer) clearInterval(this.timer);
      this.timer = null;
      this.gen++;
      this.pending = false;
      this.cache = null;
      this.frame = null;
      this.known = null;
      this.armed = false;
    }
    this.sync();
  }

  /** Probe positions, enables or the circuit changed: tell the engine what to record. */
  changed() {
    this.gen++;
    this.dirty = true;
    this.known = null;
    this.sync();
    if (!this.active) {
      this.cache = null;
      this.frame = null;
    }
  }
  /** Send the wanted list to the engine if it changed (an empty list while closed or idle). */
  sync() {
    const req = this.active ? this.wanted : [];
    const key = JSON.stringify(req);
    if (key === this.sent) return;
    this.sent = key;
    void simTraceSet(req).catch(() => {});
  }

  // ---- settings (each one re-windows the display) ----
  private rewindow() {
    this.gen++;
    this.dirty = true;
    this.known = null;
    this.render();
  }
  setEnabled(i: number, on: boolean) {
    this.chans[i].en = on;
    this.changed();
    this.render();
  }
  setVdiv(i: number, v: number) {
    this.chans[i].vdiv = v;
  }
  setPos(i: number, p: number) {
    this.chans[i].pos = Math.max(-4, Math.min(4, p));
  }
  setTimeDiv(s: number) {
    this.timeDiv = s;
    this.rewindow();
  }
  setSrc(i: 0 | 1) {
    this.src = i;
    this.render();
  }
  setEdge(e: Edge) {
    this.edge = e;
    this.render();
  }
  setLevel(v: number) {
    if (Number.isFinite(v)) this.level = v;
    this.render();
  }
  setMode(m: Mode) {
    this.mode = m;
    if (m === 'single') this.arm();
    else this.armed = false;
    this.render();
  }
  /** Single: wait for the next trigger after the data seen so far. */
  arm() {
    this.mode = 'single';
    this.armed = true;
    // The cache can be stale (Stop pauses pulling while the engine keeps recording), so the arm time is
    // the engine's time at the next pull, not the cached `tEnd`: edges that happened while stopped
    // must not satisfy the new capture.
    this.armFresh = true;
    this.gen++; // a pull already in flight predates the click: drop it
    this.armT = Infinity;
    this.running = true;
    this.frame = null;
    this.dirty = true;
  }
  setRunning(on: boolean) {
    if (on === this.running && !this.armed) return;
    if (on && this.mode === 'single') return this.arm();
    this.running = on;
    if (on) {
      this.dirty = true;
      this.known = null;
    }
  }
  toggleRun() {
    this.setRunning(!this.running);
  }

  // ---- acquisition ----
  async tick() {
    if (!this.active || this.pending || !this.running) return;
    this.pending = true;
    const gen = this.gen;
    try {
      const p = await simTracePull(this.span * 2, SCREEN_W, this.dirty ? null : this.known);
      if (gen !== this.gen || !this.active || !this.running) return;
      this.dirty = false;
      this.known = { epoch: p.epoch, t: p.t_end };
      if (p.unchanged && this.cache && this.cache.epoch === p.epoch) return;
      this.apply(p);
    } catch {
      // The engine may be busy loading; the next tick retries.
    } finally {
      this.pending = false;
    }
  }

  /** Take a pull: a new epoch (reset / load) clears the display first. */
  apply(p: TracePull) {
    if (this.cache && this.cache.epoch !== p.epoch) {
      this.frame = null;
      if (this.armed) this.armT = 0;
    }
    if (this.armFresh) {
      this.armFresh = false;
      this.armT = p.t_end;
    }
    const byKey = new Map(p.channels.map((c) => [c.key, c]));
    this.cache = {
      epoch: p.epoch,
      tStart: p.t_start,
      tEnd: p.t_end,
      chans: CHANNELS.map((w, i) => {
        const c = byKey.get(w);
        return c && this.chans[i].en && c.t.length ? { t: c.t, v: c.v } : null;
      }),
    };
    this.render();
  }

  /** Build the frame from the cached window per trigger mode. */
  render() {
    const c = this.cache;
    if (!c) return;
    const span = this.span;
    const pre = span * TRIG_AT;
    const src = c.chans[this.src];
    let tTrig: number | null = null;
    if (src) {
      tTrig = findTrigger(src, this.level, this.edge, {
        from: Math.max(c.tStart + pre, this.armed ? this.armT : -Infinity),
        to: c.tEnd - (span - pre),
        pick: this.armed ? 'first' : 'last',
      });
    }
    const free = (): Frame => ({ left: Math.max(0, c.tEnd - span), span, triggered: false, tTrig: null, chans: c.chans });
    if (tTrig !== null) {
      this.frame = { left: tTrig - pre, span, triggered: true, tTrig, chans: c.chans };
      if (this.armed) {
        // Single: one capture, then stop.
        this.armed = false;
        this.running = false;
      }
    } else if (this.armed) {
      // keep waiting; the old frame (if any) stays
    } else if (this.mode === 'auto') {
      this.frame = free();
    } else if (this.frame) {
      // Normal without a trigger: the last triggered frame stays on screen.
      this.frame = { ...this.frame, span, chans: c.chans };
    }
  }

  /** Test hook: forget everything (a fresh app). */
  reset() {
    this.setOpen(false);
    this.chans = [
      { en: true, vdiv: DEFAULT_VOLT_DIV, pos: -3 },
      { en: true, vdiv: DEFAULT_VOLT_DIV, pos: -3 },
    ];
    this.timeDiv = DEFAULT_TIME_DIV;
    this.src = 0;
    this.edge = 'rising';
    this.level = 2.5;
    this.mode = 'auto';
    this.running = true;
    this.sent = '[]';
  }
}

export const scope = new Scope();
