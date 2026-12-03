// Deterministic stand-in for the emulator in browser mode (no Tauri): lets Playwright shots show a
// running Blink. It advances in fixed 33 ms ticks (x speed), never by wall clock, so a scenario can
// also jump to an exact moment with `window.__mockSim.seek(seconds)`.
import type { SimSnapshot } from '../types';

export const MOCK_HALF_PERIOD_S = 1; // Blink template (blink_classic): D13 toggles every 1 simulated second
const TICK_MS = 33;
const PIN_COUNT = 70;

export class MockSim {
  loaded = false;
  running = false;
  speed = 1;
  /** Throughput ceiling in Mcycles/s (the real engine reaches ~16-37); Infinity = keeps up. */
  maxMcycles = Infinity;
  simSeconds = 0;
  program = '';
  ledIds: string[] = [];
  /** Per-part named outputs the snapshots carry (tests set it; reset clears it like the engine's). */
  partOutputs: Record<string, Record<string, number>> = {};
  /** Probed nodes the UI asked for (`sim_probe_set`) and every request made, for tests. */
  probes: { key: string; node: unknown }[] = [];
  probeCalls: string[][] = [];
  /** Voltage per probe key the snapshots report (tests set it); missing keys read open (null). */
  probeVolts: Record<string, number | null> = {};
  private pressed = new Set<string>();
  private listeners = new Set<(s: SimSnapshot) => void>();
  private timer: ReturnType<typeof setInterval> | null = null;
  private serialPending: number[] = [];
  private nextHello = 0;
  private txTicks = 0;
  private rxTicks = 0;

  loadHex(path: string) {
    this.loaded = true;
    this.running = false;
    this.program = /([a-z_0-9]+?)_(?:uno|mega2560)\.hex$/.exec(path)?.[1] ?? 'custom';
    this.resetState();
  }
  private resetState() {
    this.simSeconds = 0;
    this.nextHello = 0;
    this.serialPending = [];
    this.partOutputs = {};
  }
  reset() {
    this.resetState();
  }
  setProbes(probes: { key: string; node: unknown }[]) {
    this.probes = probes;
    this.probeCalls.push(probes.map((p) => p.key));
  }
  applySchematic(project: unknown) {
    const comps = (project as { components?: { id: string; component: string }[] })?.components ?? [];
    this.ledIds = comps.filter((c) => c.component === 'led').map((c) => c.id);
  }
  /** Named input of a part. `pressed` >= 0.5 marks the part pressed. */
  setPartInput(id: string, input: string, value: number) {
    this.inputs[id] = { ...this.inputs[id], [input]: value };
    if (input === 'pressed') {
      if (value >= 0.5) this.pressed.add(id);
      else this.pressed.delete(id);
    }
  }
  inputs: Record<string, Record<string, number>> = {};
  isPressed(id: string) {
    return this.pressed.has(id);
  }
  serialSend(bytes: number[]) {
    this.rxTicks = 2;
    this.serialPending.push(...bytes); // echo, like a sketch that prints what it reads
  }
  /** Advance simulated time (only while running). */
  tick(dt = TICK_MS / 1000) {
    if (!this.running || !this.loaded) return;
    this.simSeconds += dt * this.speed;
    if (this.program === 'serial_hello') {
      while (this.simSeconds >= this.nextHello) {
        this.serialPending.push(...new TextEncoder().encode(`Hello from Pinboard ${this.nextHello.toFixed(0)}\r\n`));
        this.nextHello += 1;
      }
    }
  }
  /** Jump to an exact simulated time (deterministic screenshots). */
  seek(seconds: number) {
    this.simSeconds = seconds;
    this.emit();
  }
  private d13() {
    if (!this.loaded || this.program !== 'blink_classic') return false;
    if (!this.running && this.simSeconds === 0) return false; // freshly reset board: pins low
    return Math.floor(this.simSeconds / MOCK_HALF_PERIOD_S) % 2 === 0;
  }
  snapshot(): SimSnapshot {
    const high = this.d13();
    const pins: { level: boolean; driven: boolean | null; pwm_duty?: number | null }[] = Array.from({ length: PIN_COUNT }, () => ({ level: false, driven: null }));
    const pwm = (i: number, duty: number) => (pins[i] = { level: true, driven: true, pwm_duty: duty } as (typeof pins)[number]);
    if (this.loaded && this.program === 'blink_classic') pins[13] = { level: high, driven: high };
    if (this.loaded && this.program === 'millis_pwm') {
      pwm(9, 64 / 255);
      pwm(5, 128 / 255);
    }
    const serial = this.serialPending.length ? [{ usart: 0, bytes: this.serialPending }] : [];
    if (serial.length) this.txTicks = 2;
    this.serialPending = [];
    const tx = this.txTicks > 0;
    const rx = this.rxTicks > 0;
    if (this.txTicks > 0) this.txTicks--;
    if (this.rxTicks > 0) this.rxTicks--;
    return {
      loaded: this.loaded,
      running: this.running,
      cycles: Math.round(this.simSeconds * 16e6),
      sim_seconds: this.simSeconds,
      speed: this.speed,
      pins,
      leds: this.ledIds.map((id) => ({ id, brightness: this.program === 'millis_pwm' ? 0.25 * 0.6 : high ? 1 : 0 })),
      board_leds: { l: high, tx, rx, on: this.loaded },
      serial,
      error: null,
      circuit_error: null,
      mcycles_per_s: this.running ? Math.min(16 * this.speed, this.maxMcycles) : 0,
      part_outputs: this.partOutputs,
      probe_voltages: Object.fromEntries(this.probes.map((p) => [p.key, this.probeVolts[p.key] ?? null])),
    };
  }
  emit() {
    const s = this.snapshot();
    for (const l of this.listeners) l(s);
  }
  subscribe(cb: (s: SimSnapshot) => void): () => void {
    this.listeners.add(cb);
    if (!this.timer) {
      this.timer = setInterval(() => {
        this.tick();
        this.emit();
      }, TICK_MS);
    }
    return () => {
      this.listeners.delete(cb);
      if (!this.listeners.size && this.timer) {
        clearInterval(this.timer);
        this.timer = null;
      }
    };
  }
}

export const mockSim = new MockSim();
if (typeof window !== 'undefined') (window as unknown as { __mockSim: MockSim }).__mockSim = mockSim;
