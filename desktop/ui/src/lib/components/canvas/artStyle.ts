// Unified art style: palette per board and the filter for which art labels are shown.
export interface Palette {
  top: string; // PCB gradient, top
  bottom: string; // PCB gradient, bottom
  edge: string; // outline
}

export const PALETTES: Record<string, Palette> = {
  uno: { top: '#1f9db8', bottom: '#0c6f8f', edge: '#0a5670' }, // teal-blue
  mega2560: { top: '#19b39a', bottom: '#0b8575', edge: '#08665a' }, // teal
};

export const PART_FILL: Record<string, string> = {
  chip_black: '#232830',
  connector_black: '#171a20',
  metal: '#cfd4dc',
  capacitor_tan: '#d8bd8a',
  resistor_body: '#c9b49a',
  led_yellow: '#f2c230',
  led_green: '#37d27a',
  led_red: '#f0483e',
};

const norm = (t: string) => t.replace(/\s+/g, ' ').trim();

/** Board identity and section labels stay; per-pin names (A0, 13, GND...) go to the hover tooltip. */
const KEEP = new Set([
  'ANALOG IN',
  'DIGITAL',
  'POWER',
  'ARDUINO',
  'UNO',
  'MEGA 2560',
  'WWW.ARDUINO.CC',
  'ARDUINO.ORG',
  'MADE IN',
  'ITALY',
  'ICSP',
  'L',
  'TX',
  'RX',
  'ON',
]);

export const keepLabel = (text: string): boolean => KEEP.has(norm(text).toUpperCase());
export const labelText = norm;

/** SVG path for an arc shape from art.json (angles in degrees, counter-clockwise in a y-up frame). */
export function arcPath(x: number, y: number, r: number, startDeg: number, sweepDeg: number): string {
  const a0 = (startDeg * Math.PI) / 180;
  const a1 = ((startDeg + sweepDeg) * Math.PI) / 180;
  const pt = (a: number) => `${x + r * Math.cos(a)} ${y - r * Math.sin(a)}`;
  if (Math.abs(sweepDeg) >= 359.9) return `M ${x - r} ${y} a ${r} ${r} 0 1 0 ${2 * r} 0 a ${r} ${r} 0 1 0 ${-2 * r} 0`;
  return `M ${pt(a0)} A ${r} ${r} 0 ${Math.abs(sweepDeg) > 180 ? 1 : 0} ${sweepDeg > 0 ? 0 : 1} ${pt(a1)}`;
}
