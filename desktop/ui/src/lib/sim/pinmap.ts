// Header pin name -> index into `SimSnapshot.pins` (Arduino pin number).
// Uno: D0..D13, A0..A5 = 14..19. Mega: D0..D53, A0..A15 = 54..69.
export function pinIndex(name: string, board: string): number | null {
  const m = /^([DA])(\d+)$/.exec(name);
  if (!m) return null;
  const n = Number(m[2]);
  if (m[1] === 'D') return n;
  return (board === 'mega2560' ? 54 : 14) + n;
}

/** Tooltip text for a pin state, e.g. "HIGH (output)". */
export function describeLevel(p: { level: boolean; driven: boolean | null; pwm_duty?: number | null } | undefined): string | null {
  if (!p) return null;
  if (p.pwm_duty != null && p.driven !== null) return `PWM ${Math.round(p.pwm_duty * 100)}% (output)`;
  return `${p.level ? 'HIGH' : 'LOW'} (${p.driven === null ? 'input' : 'output'})`;
}
