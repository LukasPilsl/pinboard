// Inverse of toProject (circuit/wires.ts): engine `Project` JSON -> store state.
import type { BB, CoreNode, Part, Wire, WireColorName, WireEnd } from '../circuit/types';
import { WIRE_COLORS } from '../circuit/wires';

const PRESET: Record<string, string> = { Full: 'full', Half: 'half', FullSplit: 'full_split', Mini: 'mini' };
const ROT: Record<string, number> = { R0: 0, R90: 1, R180: 2, R270: 3 };

export function holeId(h: any): string {
  if (h?.Rail) return `${h.Rail.side === 'Top' ? 'T' : 'B'}${h.Rail.polarity === 'Plus' ? '+' : '-'}${h.Rail.index}`;
  return `${h.Strip.col}${h.Strip.row}`;
}
function endOf(n: CoreNode): WireEnd {
  if ('BoardPin' in n) return { kind: 'board', pin: n.BoardPin };
  if ('Hole' in n) return { kind: 'hole', bb: n.Hole.breadboard, hole: holeId(n.Hole.hole) };
  return { kind: 'part', part: n.Pin.component, pin: n.Pin.pin };
}
const endKey = (e: any) => (e?.kind === 'board' ? `b:${e.pin}` : e?.kind === 'hole' ? `h:${e.bb}:${e.hole}` : `p:${e?.part}:${e?.pin}`);
const sameNode = (a: CoreNode, b: CoreNode) => JSON.stringify(a) === JSON.stringify(b);

export interface Loaded {
  board: string;
  bbs: BB[];
  parts: Part[];
  wires: Wire[];
}
/** Missing or malformed fields fall back to an empty circuit (a new project has an empty schematic). */
export function fromProject(p: any): Loaded {
  const bbs: BB[] = (p?.breadboards ?? []).map((b: any) => ({
    id: b.id,
    preset: PRESET[b.preset] ?? 'full',
    x: b.origin_cell?.x ?? 0,
    y: b.origin_cell?.y ?? 0,
    rot: typeof b.rotation === 'number' ? b.rotation : (ROT[b.rotation] ?? 0),
  }));
  const parts: Part[] = (p?.components ?? []).map((c: any) => {
    const props = {
      ...(c.resistance_ohm != null ? { resistance_ohm: c.resistance_ohm } : {}),
      ...(c.color != null ? { color: c.color } : {}),
    };
    if (c.ground != null) {
      const { x_mm: x, y_mm: y } = c.ground;
      // The engine refuses these on load; a hand-fed file gets the same clear error here.
      if (typeof x !== 'number' || typeof y !== 'number' || !Number.isFinite(x) || !Number.isFinite(y) || Math.abs(x) > 1e5 || Math.abs(y) > 1e5) {
        throw new Error(`part '${c.id}': ground position must be finite numbers x_mm and y_mm within 100000 mm`);
      }
      return { id: c.id, component: c.component, bb: -1, hole: '', rot: ROT[c.rotation] ?? 0, ground: { x, y }, props };
    }
    return { id: c.id, component: c.component, bb: c.origin?.[0] ?? 0, hole: holeId(c.origin?.[1]), rot: ROT[c.rotation] ?? 0, props };
  });
  const colors: { a: CoreNode; b: CoreNode; color: number }[] = p?.wire_colors ?? [];
  const ui: any[] = Array.isArray(p?.ui?.wires) ? p.ui.wires : [];
  const used = new Set<number>();
  // Restored ids are de-duplicated; fallback ids skip every id in use.
  const taken = new Set<string>();
  const claim = (id: string | undefined): string => {
    let n = 1;
    let out = id && !taken.has(id) ? id : '';
    while (!out) {
      const c = `w${n++}`;
      if (!taken.has(c) && !reservedIds.has(c)) out = c;
    }
    taken.add(out);
    return out;
  };
  const reservedIds = new Set<string>(ui.map((u) => u?.id).filter((x) => typeof x === 'string'));
  const wires: Wire[] = (p?.wires ?? []).map((w: any, i: number) => {
    const a = endOf(w.a);
    const b = endOf(w.b);
    // Saved UI record: same position first (saved in wire order), else first unused with the same endpoints.
    const fits = (j: number) => ui[j] && !used.has(j) && endKey(ui[j].a) === endKey(a) && endKey(ui[j].b) === endKey(b);
    const j = fits(i) ? i : ui.findIndex((_, k) => fits(k));
    if (j >= 0) {
      used.add(j);
      const u = ui[j];
      return { id: claim(u.id), a: u.a, b: u.b, color: u.color, colorSet: true, via: u.via ?? [], mid: u.mid ?? null } as Wire;
    }
    const c = colors.find((x) => sameNode(x.a, w.a) && sameNode(x.b, w.b));
    const color = (WIRE_COLORS[c?.color ?? i % WIRE_COLORS.length]?.name ?? 'blue') as WireColorName;
    return { id: claim(undefined), a, b, color, colorSet: true, via: [], mid: null };
  });
  return { board: p?.board ?? 'uno', bbs, parts, wires };
}
