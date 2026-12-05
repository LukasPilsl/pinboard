// Shared geometry for the leaded semiconductor packages (not a part: the registry only loads `.svelte`).
// Frame: footprint mm, pin 0 at the origin, pins on y = 0. The art is a front view: the body sits ABOVE the
// pin row and short legs run down to the pins (the part hits the board with its pins, like a real one).
// The matching modules declare `body: { anchor: 'below', margin: height - 1.2 }` so the hit box is the
// footprint box that reaches up from just under the pins.

interface Pin {
  x: number;
  y: number;
}

/** Package palette (illustration colours, theme independent). */
export const PKG = {
  plastic: '#1b1d22',
  plasticHi: '#2c2f36',
  rim: '#44484f',
  print: '#e9ecf1',
  printDim: '#aeb4be',
  steel: '#b9bfca',
  steelDark: '#7f8793',
  tab: '#aab1bc',
  tabHi: '#d9dee6',
  tabHole: '#2a2e35',
} as const;

const mid = (pins: Pin[]) => (pins[0].x + pins[pins.length - 1].x) / 2;

/** TO-92: half-round body, flat face toward the viewer, 4.8 mm wide. */
export function to92(pins: Pin[]) {
  const cx = mid(pins);
  const r = 2.4;
  const flatY = -0.8; // bottom of the body, legs run from here to the pins
  const shoulderY = flatY - 1.7;
  const x0 = cx - r;
  const x1 = cx + r;
  return {
    cx,
    r,
    flatY,
    top: shoulderY - r,
    body: `M ${x0} ${flatY} L ${x0} ${shoulderY} A ${r} ${r} 0 0 1 ${x1} ${shoulderY} L ${x1} ${flatY} Z`,
    // Lighter inner arc: the dome catching the light.
    shine: `M ${x0 + 0.55} ${shoulderY + 0.2} A ${r - 0.55} ${r - 0.55} 0 0 1 ${cx + 0.3} ${shoulderY - r + 0.55}`,
    legs: pins.map((p) => ({ x: p.x, y0: flatY, y1: p.y })),
    labelY: flatY - 1.0,
  };
}

/** TO-220: black plastic body with a metal tab and hole on top, 10 mm wide. */
export function to220(pins: Pin[]) {
  const cx = mid(pins);
  const w = 10.0;
  const bodyBottom = -3.4;
  const bodyTop = -11.6;
  const tabTop = -15.6;
  return {
    cx,
    x0: cx - w / 2,
    w,
    bodyTop,
    bodyH: bodyBottom - bodyTop,
    tabTop,
    tabH: bodyTop - tabTop,
    holeY: tabTop + 2.2,
    legs: pins.map((p) => ({ x: p.x, y0: bodyBottom, y1: p.y })),
  };
}

/**
 * Pin letters for a leaded part, left to right as drawn: first letter of each pin name (emitter -> E,
 * gate -> G). `y` is the text baseline, below the pin row and inside the footprint box (the box
 * reaches 2.2 mm under the pins, clear of the pin rings). `title` is the accessible tooltip.
 */
export function pinLetters(pins: { name: string; x: number }[]) {
  const sorted = [...pins].sort((a, b) => a.x - b.x);
  return {
    y: 1.95,
    size: 0.9,
    letters: sorted.map((p) => ({ x: p.x, ch: p.name.charAt(0).toUpperCase(), name: p.name })),
    title: 'Pins left to right: ' + sorted.map((p) => p.name).join(', '),
  };
}
