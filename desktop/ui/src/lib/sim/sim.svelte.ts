// Live simulation state: the latest `sim-snapshot`, eased LED brightness, held buttons, and the
// Run/Stop/Reset/speed/template actions the top bar and menus call. One shared instance.
import { dialogPickHex, onSimSnapshot, simLoadHex, simPause, simReset, simRun, simSetPartInput, simSetSpeed, simStop, templateLoad } from '../api';
import type { CircuitStore } from '../circuit/store.svelte';
import { serial } from '../program/serialStore.svelte';
import type { SimSnapshot } from '../types';
import { ease } from './ease';
import type { PartOutputs } from './outputs';
import { describeLevel, pinIndex } from './pinmap';

const baseName = (p: string) => p.split(/[\\/]/).pop() ?? p;

class SimStore {
  snap = $state<SimSnapshot | null>(null);
  /** Requested speed multiplier (the slider owns it). */
  speed = $state(1);
  /** Board clock in Hz (from board data), set by the shell. */
  clockHz = $state(16_000_000);
  /** Name of the loaded template or hex file. */
  program = $state<string | null>(null);
  /** Eased brightness 0..1 per LED part id. */
  brightness = $state<Record<string, number>>({});
  /** Input values by part id then input name (`pressed`, `position`, ...). Missing: the part module's default. */
  inputs = $state<Record<string, Record<string, number>>>({});
  /** Latest engine `part_outputs` by part id then output name; empty when stopped. */
  partOutputs = $state<PartOutputs>({});
  private targets: Record<string, number> = {};
  /** Set from Stop until `simStop()` resolves: snapshots from before the stop must not relight LEDs. */
  private stopping = false;
  private started = false;
  private last = 0;

  get loaded() {
    return this.snap?.loaded ?? false;
  }
  get running() {
    return this.snap?.running ?? false;
  }
  /** Frozen mid-run: not running, but time has advanced (Pause keeps state, Stop resets it). */
  get paused() {
    return this.loaded && !this.running && (this.snap?.cycles ?? 0) > 0;
  }
  /** Speed the engine really achieves (1.0 = real time), or null when stopped / not measured. */
  get achieved(): number | null {
    return achievedSpeed(this.running, this.snap?.mcycles_per_s ?? 0, this.clockHz);
  }
  get simSeconds() {
    return this.snap?.sim_seconds ?? 0;
  }
  get error() {
    return this.snap?.error ?? this.snap?.circuit_error ?? null;
  }
  /** Board LEDs by art name (ON is USB power: always lit). */
  get boardLeds(): Record<string, boolean> {
    const b = this.snap?.board_leds;
    return { ON: true, L: !!b?.l, TX: !!b?.tx, RX: !!b?.rx };
  }
  /** `HIGH (output)` etc. for a header pin name, or null when unknown. */
  pinLevel(name: string, board: string): string | null {
    const i = pinIndex(name, board);
    return i === null || !this.loaded ? null : describeLevel(this.snap?.pins[i]);
  }

  /** Subscribe to snapshots once. */
  start() {
    if (this.started) return;
    this.started = true;
    serial.start();
    void onSimSnapshot((s) => {
      // A still-running (cycles > 0) snapshot that was emitted before Stop would repaint the LEDs and clock.
      // A still-running (cycles > 0) snapshot that was emitted before Stop would repaint the LEDs and clock.
      if (this.stopping && s.cycles > 0) return;
      this.snap = s;
      this.partOutputs = s.loaded ? (s.part_outputs ?? {}) : {};
      this.targets = Object.fromEntries(s.leds.map((l) => [l.id, l.brightness]));
    });
    if (typeof requestAnimationFrame === 'function') requestAnimationFrame(this.frame);
  }

  private frame = (t: number) => {
    const dt = this.last ? Math.min(t - this.last, 100) : 16;
    this.last = t;
    let changed = false;
    const next: Record<string, number> = {};
    for (const id of new Set([...Object.keys(this.targets), ...Object.keys(this.brightness)])) {
      const cur = this.brightness[id] ?? 0;
      const v = ease(cur, this.targets[id] ?? 0, dt);
      next[id] = v;
      if (v !== cur) changed = true;
    }
    if (changed || Object.keys(next).length !== Object.keys(this.brightness).length) this.brightness = next;
    requestAnimationFrame(this.frame);
  };

  run = () => (this.loaded ? simRun() : Promise.resolve());
  pause = () => simPause();
  /** Stop = reset to the start: time 0, LEDs dark at once (no easing from stale brightness). */
  stop = async () => {
    this.stopping = true;
    this.targets = {};
    this.brightness = {};
    this.partOutputs = {};
    try {
      await simStop();
    } finally {
      this.stopping = false;
    }
  };
  reset = () => simReset();
  setSpeed(v: number, store: CircuitStore) {
    this.speed = v;
    simSetSpeed(v).catch((e) => store.toast(`Could not set speed: ${e}`, 'error', 9000));
  }
  /** Set a named input of a part (the one engine input path: `sim_set_part_input`). */
  setInput(partId: string, input: string, value: number) {
    if (this.inputs[partId]?.[input] === value) return;
    this.inputs = { ...this.inputs, [partId]: { ...this.inputs[partId], [input]: value } };
    void simSetPartInput(partId, input, value);
  }

  /** Place the template's starter circuit, load its hex for `board`, and toast. */
  async loadTemplate(id: string, board: string, store: CircuitStore) {
    try {
      const info = await templateLoad(id, board);
      if (info.circuit) store.loadTemplateCircuit(info.circuit);
      await simLoadHex(info.hex_path, board);
      this.program = info.name;
      serial.clear();
      store.toast(`Loaded ${info.name} - press Run`, 'info');
    } catch (e) {
      store.toast(`Could not load template: ${e}`, 'error', 9000);
    }
  }

  /** `Load hex...`: pick a file and load it into the simulated board. */
  async loadHexFile(board: string, store: CircuitStore) {
    try {
      const path = await dialogPickHex();
      if (!path) return;
      await simLoadHex(path, board);
      this.program = baseName(path);
      serial.clear();
      store.toast(`Loaded ${this.program} - press Run`, 'info');
    } catch (e) {
      store.toast(`Could not load hex: ${e}`, 'error', 9000);
    }
  }
}

export const sim = new SimStore();

/** Achieved speed (1.0 = real time) from measured Mcycles/s and the clock in Hz. */
export function achievedSpeed(running: boolean, mcyclesPerS: number, clockHz: number): number | null {
  return running && mcyclesPerS > 0 ? mcyclesPerS / (clockHz / 1e6) : null;
}
