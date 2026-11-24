// Pin world coordinates (mm, y down, same frame as art.json) and hit-testing.
import type { BoardData, PinDef } from '../../board';

export interface Pin {
  /** Unique per physical pin: `header#index` (names repeat, e.g. GND). */
  id: string;
  name: string;
  x: number;
  y: number;
  header: string;
  /** Tooltip title, e.g. "D13". */
  title: string;
  /** Tooltip detail, e.g. "PB7 / SCK / LED_BUILTIN". */
  detail: string;
}

const NAMES: Record<string, string> = {
  GND: 'Ground',
  '5V': '5 V supply',
  '3V3': '3.3 V supply',
  VIN: 'Input voltage',
  IOREF: 'I/O reference',
  RESET: 'Reset (active low)',
  AREF: 'Analog reference',
  NC: 'Not connected',
};

/** Human description of a pin, from its board.toml entry. */
export function describePin(name: string, def?: PinDef): string {
  if (!def) return NAMES[name] ?? '';
  const parts: string[] = [];
  if (def.port !== undefined) parts.push(`P${def.port}${def.bit}`);
  if (def.spi) parts.push(def.spi.toUpperCase());
  if (def.i2c) parts.push(def.i2c.toUpperCase());
  if (def.uart) parts.push(`${def.uart.role.toUpperCase()}${def.uart.n}`);
  // Analog pins read "PC0 / ADC0" (title "A0"); digital-named pins with an ADC channel add "A<n>".
  if (def.analog !== undefined) parts.push(name[0] === 'A' ? `ADC${def.analog}` : `A${def.analog} / ADC${def.analog}`);
  if (def.pwm) parts.push(`PWM T${def.pwm.timer}${def.pwm.channel}`);
  if (def.ext_interrupt !== undefined) parts.push(`INT${def.ext_interrupt}`);
  if (name === 'D13') parts.push('LED_BUILTIN');
  return parts.join(' / ');
}

/** SDA/SCL header pins are aliases of the pin carrying that I2C role (A4/A5 on the Uno). */
function aliasOf(name: string, pins: PinDef[]): PinDef | undefined {
  if (name !== 'SDA' && name !== 'SCL') return undefined;
  return pins.find((p) => p.i2c === name.toLowerCase());
}

/** All header pins in world coordinates. Layout rules: docs/board-format.md "Header pins". */
export function boardPins(data: BoardData): Pin[] {
  const { board } = data;
  const H = board.layout.height_mm;
  const defs = new Map(board.pins.map((p) => [p.name, p]));
  const out: Pin[] = [];
  for (const h of board.layout.headers) {
    const pins = h.pins ?? [];
    if (!pins.length) continue;
    const rows = h.rows ?? 1;
    const cols = h.cols ?? pins.length;
    pins.forEach((name, i) => {
      let x: number;
      let y: number; // Eagle frame (y up)
      if (rows === 1) {
        x = h.x_mm + (i - (cols - 1) / 2) * 2.54;
        y = h.y_mm;
      } else {
        // Two-row header running along y (Mega XIO): column-major pairs, pad 1 at the top.
        x = h.x_mm + (i % 2 ? 1.27 : -1.27);
        y = h.y_mm + ((cols - 1) / 2) * 2.54 - 2.54 * Math.floor(i / 2);
      }
      const d = defs.get(name);
      const alias = d ? undefined : aliasOf(name, board.pins);
      const detail = alias ? `= ${alias.name} / ${describePin(alias.name, alias)}` : describePin(name, d);
      out.push({ id: `${h.name}#${i}`, name, x, y: H - y, header: h.name, title: name, detail });
    });
  }
  return out;
}

/** Nearest pin within `radius` mm of world point (wx, wy), or null. */
export function pinAt(pins: Pin[], wx: number, wy: number, radius = 1.27): Pin | null {
  let best: Pin | null = null;
  let bd = radius * radius;
  for (const p of pins) {
    const d = (p.x - wx) ** 2 + (p.y - wy) ** 2;
    if (d <= bd) {
      bd = d;
      best = p;
    }
  }
  return best;
}
