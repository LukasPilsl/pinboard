// Voltmeter display: fixed 4 significant digits, auto V / mV, separate sign (the readout reserves
// the sign column so the digits never shift).

export interface VoltText {
  /** `-` (U+2212) for a negative reading, else empty. */
  sign: '' | '−';
  /** Digits with a decimal point, e.g. `3.300`, `12.50`, `499.5`, `0.0105`. */
  num: string;
  unit: 'V' | 'mV';
}

/** Below this magnitude (0.5 uV) a reading is shown as exactly zero. */
const ZERO_V = 5e-7;

export function formatVolts(v: number): VoltText {
  const av = Math.abs(v);
  if (!Number.isFinite(av) || av < ZERO_V) return { sign: '', num: '0.000', unit: 'V' };
  const sign = v < 0 ? '−' : '';
  if (av >= 0.9995) return { sign, num: av >= 1000 ? av.toFixed(0) : av.toPrecision(4), unit: 'V' };
  const mv = av * 1000;
  return { sign, num: mv < 0.1 ? mv.toFixed(4) : mv.toPrecision(4), unit: 'mV' };
}

/** Plain text of a reading, e.g. `-3.300 V`. */
export const voltText = (v: number): string => {
  const t = formatVolts(v);
  return `${t.sign}${t.num} ${t.unit}`;
};
