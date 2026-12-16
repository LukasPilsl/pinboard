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

/** Flat component colours for the start-screen board cards (real board colours, no shading). */
export const CARD_ART = { usb: '#c9ced6', header: '#1b1f25', chip: '#262b33', pad: '#e8edf1', led: '#ffb000' };

/** Corner radius (mm) shared by every part body so nothing looks cut from a different sheet. */
export const R_BODY = 0.45;
export const R_SMD = 0.3;
/** Silkscreen: one colour, one opacity, one stroke weight. */
export const SILK = { color: '#f2f6f7', opacity: 0.8, stroke: 0.24 };
/**
 * Label sizes snap to two steps so type reads as one family. Source sizes in art.json cluster at
 * 0.8-1.7 mm (section/pin captions) and 3.17 mm (the board name, UNO R3 / MEGA 2560 R3). The generator
 * drops brand strings (Arduino, URLs, TM, origin marking), so no url line is left; 2.6 separates the
 * board name from the captions, so only the board name gets the large step.
 */
export const LABEL_LARGE = 2.0;
export const LABEL_SMALL = 1.3;
export const labelSize = (mm: number): number => (mm >= 2.6 ? LABEL_LARGE : LABEL_SMALL);

export interface Box {
  x0: number;
  y0: number;
  x1: number;
  y1: number;
}
export interface HoleC {
  x: number;
  y: number;
  r: number;
}
export interface LabelIn {
  text: string;
  x: number;
  y: number;
  size: number;
  rot: number; // 0 or 90
  end: boolean; // text-anchor end
}
export const HOLE_CLEAR = 2; // mm, label box to mounting-hole ring
export const LABEL_CLEAR = 1.2; // mm, label box to label box

/** Bounding box (mm) of a rendered label; width is estimated from char count. */
export function labelBox(l: LabelIn): Box {
  const len = l.text.length * l.size * 0.6;
  const a = l.size * 0.75;
  const d = l.size * 0.25;
  if (l.rot === 0) {
    const x0 = l.end ? l.x - len : l.x;
    return { x0, y0: l.y - a, x1: x0 + len, y1: l.y + d };
  }
  // rotate(-90): text reads upward from (x, y)
  return { x0: l.x - a, y0: l.y - len, x1: l.x + d, y1: l.y };
}
const gapBoxes = (a: Box, b: Box) => Math.hypot(Math.max(a.x0 - b.x1, b.x0 - a.x1, 0), Math.max(a.y0 - b.y1, b.y0 - a.y1, 0));
/** Gap from a box to a circle's ring (negative: overlaps). */
export const gapHole = (b: Box, h: HoleC): number =>
  Math.hypot(Math.max(b.x0 - h.x, h.x - b.x1, 0), Math.max(b.y0 - h.y, h.y - b.y1, 0)) - h.r;

const clear = (l: LabelIn, holes: HoleC[], placed: Box[]): boolean => {
  const b = labelBox(l);
  return holes.every((h) => gapHole(b, h) >= HOLE_CLEAR) && placed.every((o) => gapBoxes(b, o) >= LABEL_CLEAR);
};

/**
 * Keep a label clear of mounting-hole rings (HOLE_CLEAR) and already-placed labels (LABEL_CLEAR).
 * Nudges along the label's own axis (smallest move, either way) up to 4 mm; otherwise shrinks one step and
 * retries; as a last resort nudges up to 40 mm at the small size. Returns the adjusted label and its box.
 */
export function resolveLabel(l: LabelIn, holes: HoleC[], placed: Box[]): { label: LabelIn; box: Box } {
  const sizes = l.size > LABEL_SMALL ? [l.size, LABEL_SMALL] : [l.size];
  const axis = l.rot === 0 ? 'x' : 'y';
  for (const [size, maxMove] of [...sizes.map((s) => [s, 4] as const), [sizes[sizes.length - 1], 40] as const]) {
    for (let m = 0; m <= maxMove + 1e-9; m += 0.1) {
      for (const sgn of m === 0 ? [0] : [-1, 1]) {
        const c: LabelIn = { ...l, size, [axis]: l[axis] + sgn * m };
        if (clear(c, holes, placed)) return { label: c, box: labelBox(c) };
      }
    }
  }
  const c = { ...l, size: sizes[sizes.length - 1] };
  return { label: c, box: labelBox(c) };
}

/** Which uniform fill a part body gets, by art kind. */
export function bodyFill(kind: string, color: string | undefined, id = ''): string {
  if (color === 'metal') return 'url(#metal)';
  if (kind === 'header' || kind === 'dc_jack') return `url(#plastic-${id})`;
  if (color === 'chip_black') return `url(#ic-${id})`;
  if (color === 'capacitor_tan' || color === 'resistor_body') return `url(#smd-${id})`;
  return PART_FILL[color ?? ''] ?? '#888';
}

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
  'UNO R3',
  'MEGA 2560',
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

/** Gold pads to draw: header pads (they become sockets) and other pads, minus the DC jack's solder pads, which
 * read as three stray gold circles under the black jack body. Mounting holes are not copper pads, so they stay. */
export function visiblePads<S extends { t: string; x?: number; y?: number; color?: string }>(
  shapes: S[],
  components: { kind: string; bbox: number[] }[],
): S[] {
  const jacks = components.filter((c) => c.kind === 'dc_jack');
  return shapes.filter(
    (s) =>
      s.t === 'circle' &&
      s.color === 'pad_gold' &&
      !jacks.some((j) => s.x! >= j.bbox[0] && s.x! <= j.bbox[2] && s.y! >= j.bbox[1] && s.y! <= j.bbox[3]),
  );
}
