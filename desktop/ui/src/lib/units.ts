// Resistor values and ohm formatting. Ported from the removed egui palette.

/** "220", "4.7k", "1M". */
export function fmtOhm(v: number): string {
  const [x, unit] = v >= 1e6 ? [v / 1e6, 'M'] : v >= 1e3 ? [v / 1e3, 'k'] : [v, ''];
  return `${x.toFixed(2).replace(/0+$/, '').replace(/\.$/, '')}${unit}`;
}

const E12 = [1.0, 1.2, 1.5, 1.8, 2.2, 2.7, 3.3, 3.9, 4.7, 5.6, 6.8, 8.2];

/** E12 values from 10 ohm to 8.2 Mohm, ascending. */
export function e12Values(): number[] {
  const v: number[] = [];
  for (let d = 1; d <= 6; d++) for (const b of E12) v.push(Math.round(b * 10 ** d * 10) / 10);
  return v;
}

export const LED_COLORS = ['red', 'green', 'yellow', 'blue', 'white'] as const;
