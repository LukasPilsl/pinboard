// Serial helpers shared by the Serial Monitor and Plotter. Mirrors app/src/ui/serial.rs and
// app/src/ui/program/plotter_data.rs (the egui versions).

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
}

/** Bounded series buffers fed by lines; unlabeled values are named `value1..n`. */
export class PlotData {
  series: PlotSeries[] = [];
  xs: number[] = [];
  private lines = new LineBuffer();

  feed(bytes: number[]): boolean {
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
        if (this.series.length >= MAX_SERIES) return;
        this.series.push({ name, values: new Array(this.xs.length).fill(NaN) });
        k = this.series.length - 1;
      }
      row.set(k, t.value);
    });
    this.xs.push(idx);
    this.series.forEach((s, k) => s.values.push(row.get(k) ?? NaN));
    if (this.xs.length > MAX_POINTS) {
      this.xs.shift();
      this.series.forEach((s) => s.values.shift());
    }
    return true;
  }

  clear() {
    this.series = [];
    this.xs = [];
    this.lines = new LineBuffer();
  }
}
