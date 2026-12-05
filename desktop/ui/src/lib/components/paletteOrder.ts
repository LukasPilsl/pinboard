/** Palette section order and headings: the one place that decides how component categories are listed. */
export const CATEGORY_ORDER = ['wiring', 'passive', 'active', 'input', 'sensor', 'output', 'ic', 'power', 'breadboard'] as const;

const LABELS: Record<string, string> = {
  wiring: 'Wiring',
  passive: 'Passive',
  active: 'Semiconductors',
  input: 'Input',
  sensor: 'Sensors',
  output: 'Output',
  ic: 'ICs',
  power: 'Power',
  breadboard: 'Breadboards',
};

export const categoryLabel = (c: string): string => LABELS[c] ?? (c ? c[0].toUpperCase() + c.slice(1) : 'Other');

/** Distinct categories in display order: known ones first (CATEGORY_ORDER), unknown ones after, alphabetical. Never drops one. */
export function orderCategories(cats: Iterable<string>): string[] {
  const rank = (c: string) => {
    const i = (CATEGORY_ORDER as readonly string[]).indexOf(c);
    return i < 0 ? CATEGORY_ORDER.length : i;
  };
  return [...new Set(cats)].sort((a, b) => rank(a) - rank(b) || a.localeCompare(b));
}
