// Serial helpers shared by the Serial Monitor and Plotter. Ported from the removed egui app's
// serial and plotter parsing (Phase 8).

export type LineEnding = 'none' | 'nl' | 'cr' | 'both';
export const LINE_ENDINGS: { id: LineEnding; label: string }[] = [
  { id: 'none', label: 'No line ending' },
  { id: 'nl', label: 'Newline' },
  { id: 'cr', label: 'Carriage Return' },
  { id: 'both', label: 'Both NL & CR' },
];

/** Bytes to send for `text` plus the chosen line ending. */
export function outgoingBytes(text: string, ending: LineEnding): number[] {
  const suffix = { none: '', nl: '\n', cr: '\r', both: '\r\n' }[ending];
  return Array.from(new TextEncoder().encode(text + suffix));
}

const MAX_TAIL = 64 * 1024;

/** Incremental line splitter: keeps a partial tail between chunks. */
export class LineBuffer {
  private tail = '';
  private dec = new TextDecoder();
  push(bytes: number[]): string[] {
    this.tail += this.dec.decode(new Uint8Array(bytes), { stream: true });
    const parts = this.tail.split('\n');
    this.tail = parts.pop() ?? '';
    // No newline for a long time (binary or noisy output): flush instead of growing without bound.
    if (this.tail.length > MAX_TAIL) {
      parts.push(this.tail);
      this.tail = '';
    }
    return parts.map((l) => l.replace(/\r$/, ''));
  }
  get partial(): string {
    return this.tail;
  }
}

/** One plotter line into (label, value) tokens. Separators: comma, whitespace; `label:value`. */
export function parseLine(line: string): { label: string | null; value: number }[] {
  const out: { label: string | null; value: number }[] = [];
  for (const tok of line.split(/[,\s]+/)) {
    if (!tok) continue;
    const p = tok.lastIndexOf(':');
    const label = p > 0 ? tok.slice(0, p) : null;
    const val = p > 0 ? tok.slice(p + 1) : tok;
    if (!/^[+-]?(\d+\.?\d*|\.\d+)([eE][+-]?\d+)?$|^[+-]?(inf|infinity|nan)$/i.test(val)) continue;
    const v = Number(val.replace(/^([+-]?)inf(inity)?$/i, '$1Infinity'));
    out.push({ label, value: Number.isFinite(v) ? v : NaN });
  }
  return out;
}

export const MAX_SERIES = 16;
export const MAX_POINTS = 2000;

export interface PlotSeries {
  name: string;
  values: number[];
  visible: boolean;
}

/** Bounded series buffers fed by lines; unlabeled values are named `value1..n`. */
export class PlotData {
  series: PlotSeries[] = [];
  xs: number[] = [];
  /** Simulated time (s) per row, parallel to `xs`. */
  ts: number[] = [];
  /** A label arrived while MAX_SERIES series existed (until `clear`). */
  overflowed = false;
  /** Row count shown while paused; null when live. Data keeps arriving and shows after resume. */
  private frozen: number | null = null;
  private lines = new LineBuffer();
  private time = 0;

  get paused(): boolean {
    return this.frozen !== null;
  }
  /** Number of rows in the visible view. */
  get viewLen(): number {
    return this.frozen ?? this.xs.length;
  }
  setPaused(p: boolean) {
    this.frozen = p ? this.xs.length : null;
  }

  /** Feed received bytes; `simSeconds` is the simulated time of the newest byte. */
  feed(bytes: number[], simSeconds = this.time): boolean {
    this.time = simSeconds;
    let changed = false;
    for (const l of this.lines.push(bytes)) changed = this.pushLine(l) || changed;
    return changed;
  }

  pushLine(line: string): boolean {
    const toks = parseLine(line);
    if (!toks.length) return false;
    const idx = this.xs.length ? this.xs[this.xs.length - 1] + 1 : 0;
    const row = new Map<number, number>();
    toks.forEach((t, i) => {
      const name = t.label ?? `value${i + 1}`;
      let k = this.series.findIndex((s) => s.name === name);
      if (k < 0) {
        if (this.series.length >= MAX_SERIES) {
          this.overflowed = true;
          return;
        }
        this.series.push({ name, values: new Array(this.xs.length).fill(NaN), visible: true });
        k = this.series.length - 1;
      }
      row.set(k, t.value);
    });
    this.xs.push(idx);
    this.ts.push(this.time);
    this.series.forEach((s, k) => s.values.push(row.get(k) ?? NaN));
    if (this.xs.length > MAX_POINTS) {
      this.xs.shift();
      this.ts.shift();
      this.series.forEach((s) => s.values.shift());
      if (this.frozen !== null) this.frozen = Math.max(0, this.frozen - 1);
    }
    return true;
  }

  /** Min and max of finite values of visible series in the view. */
  yExtent(): [number, number] | null {
    let r: [number, number] | null = null;
    const n = this.viewLen;
    for (const s of this.series) {
      if (!s.visible) continue;
      for (let i = 0; i < n; i++) {
        const v = s.values[i];
        if (!Number.isFinite(v)) continue;
        r = r ? [Math.min(r[0], v), Math.max(r[1], v)] : [v, v];
      }
    }
    return r;
  }

  /** CSV of the view: `sample,time_s,<series...>`; empty cells where a series has no value. */
  toCsv(): string {
    const out = ['sample,time_s,' + this.series.map((s) => s.name).join(',')];
    for (let i = 0; i < this.viewLen; i++) {
      const cells = this.series.map((s) => (Number.isNaN(s.values[i]) ? '' : String(s.values[i])));
      out.push([this.xs[i], this.ts[i].toFixed(6), ...cells].join(','));
    }
    return out.join('\n') + '\n';
  }

  clear() {
    this.series = [];
    this.xs = [];
    this.ts = [];
    this.frozen = null;
    this.overflowed = false;
    this.lines = new LineBuffer();
  }
}
