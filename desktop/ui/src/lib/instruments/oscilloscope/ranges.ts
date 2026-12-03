// Time/div and volts/div sequences (1-2-5) and their labels.

const seq125 = (fromExp: number, toExp: number): number[] => {
  const out: number[] = [];
  for (let e = fromExp; e <= toExp; e++) for (const m of [1, 2, 5]) out.push(Number(`${m}e${e}`));
  return out;
};

/** Seconds per division: 1 us .. 5 s. */
export const TIME_DIVS: readonly number[] = [...seq125(-6, 0)];
/** Volts per division: 10 mV .. 5 V. */
export const VOLT_DIVS: readonly number[] = [...seq125(-2, 0)];
export const DEFAULT_TIME_DIV = 5e-3;
export const DEFAULT_VOLT_DIV = 1;
export const H_DIVS = 10;
export const V_DIVS = 8;

/** The entry of `seq` `delta` steps from `v` (nearest if `v` is not in it), clamped to the ends. */
export function stepSeq(seq: readonly number[], v: number, delta: number): number {
  let at = 0;
  for (let i = 1; i < seq.length; i++) if (Math.abs(Math.log(seq[i] / v)) < Math.abs(Math.log(seq[at] / v))) at = i;
  return seq[Math.min(seq.length - 1, Math.max(0, at + delta))];
}

const trim = (n: number) => String(Number(n.toPrecision(3)));

/** `5 ms`, `200 µs`, `1 s`. */
export function formatTime(s: number): string {
  const a = Math.abs(s);
  if (a >= 1) return `${trim(s)} s`;
  if (a >= 1e-3) return `${trim(s * 1e3)} ms`;
  if (a >= 1e-6) return `${trim(s * 1e6)} µs`;
  return `${trim(s * 1e9)} ns`;
}

/** `1 V`, `500 mV`, `10 mV`. */
export function formatVdiv(v: number): string {
  return Math.abs(v) >= 1 ? `${trim(v)} V` : `${trim(v * 1e3)} mV`;
}

/** A voltage reading: `5.00 V`, `−120 mV`. */
export function formatV(v: number): string {
  const a = Math.abs(v);
  const sign = v < 0 ? '−' : '';
  if (a >= 0.9995) return `${sign}${a.toFixed(a >= 100 ? 0 : a >= 10 ? 1 : 2)} V`;
  if (a < 5e-4) return '0.00 V';
  return `${sign}${(a * 1e3).toFixed(a >= 0.0995 ? 0 : 1)} mV`;
}

/** `490 Hz`, `1.00 kHz`, `0.500 Hz`. */
export function formatHz(f: number): string {
  if (f >= 1e6) return `${(f / 1e6).toPrecision(3)} MHz`;
  if (f >= 1e3) return `${(f / 1e3).toPrecision(3)} kHz`;
  if (f >= 100) return `${f.toFixed(0)} Hz`;
  return `${f.toPrecision(3)} Hz`;
}
