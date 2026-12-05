// Browser-mode stand-ins for the circuit commands. Data comes from the same files the Rust side
// embeds: layouts.json (generated from core by `fixture_matches_core`) and components/*/component.toml.
import { parse } from 'smol-toml';
import layoutsJson from './layouts.json';
import { checkPlacement, legHoles, stripLabel } from './geometry';
import type {
  CheckResult,
  CircuitSpec,
  ComponentDef,
  Diagnostic,
  Layout,
  PlacementReq,
  PlacementResult,
  PresetInfo,
} from './types';

const fixture = layoutsJson as unknown as { presets: PresetInfo[]; layouts: Layout[] };

export const mockPresets = (): PresetInfo[] => fixture.presets;
export const mockLayout = (preset: string): Layout => {
  const l = fixture.layouts.find((x) => x.preset === preset);
  if (!l) throw new Error(`unknown breadboard preset '${preset}'`);
  return l;
};

const tomls = import.meta.glob('@components/*/component.toml', { query: '?raw', import: 'default', eager: true }) as Record<
  string,
  string
>;

export function mockComponents(): ComponentDef[] {
  return Object.values(tomls)
    .map((src) => {
      const t = parse(src) as any;
      return {
        name: t.component.name,
        display_name: t.component.display_name,
        category: t.component.category,
        description: t.component.description ?? '',
        hidden: !!t.component.hidden,
        mount: t.component.mount ?? 'breadboard',
        pins: t.pins,
        footprint: { width_mm: t.footprint.width_mm, height_mm: t.footprint.height_mm },
        behavior: t.behavior,
      } as ComponentDef;
    })
    .sort((a, b) => a.name.localeCompare(b.name));
}

export function mockPlacementCheck(req: PlacementReq): PlacementResult {
  const l = mockLayout(req.preset);
  const def = mockComponents().find((c) => c.name === req.component);
  if (!def) throw new Error(`unknown component '${req.component}'`);
  const p = checkPlacement(l, def, req.anchor, req.rotation, new Set(req.occupied));
  return {
    ok: p.ok,
    holes: p.holes,
    error: p.error,
    warnings: p.warning ? [{ severity: 'warning', part: null, breadboard: null, message: p.warning, holes: p.strip }] : [],
  };
}

export function mockCircuitCheck(spec: CircuitSpec): CheckResult {
  const defs = mockComponents();
  const diagnostics: Diagnostic[] = [];
  for (const p of spec.parts) {
    if (p.ground) continue;
    const bb = spec.breadboards.find((b) => b.id === p.bb);
    const def = defs.find((d) => d.name === p.component);
    if (!bb || !def) continue;
    const l = mockLayout(bb.preset);
    const r = legHoles(l, def, p.hole, p.rotation);
    if ('error' in r) {
      diagnostics.push({ severity: 'error', part: p.id, breadboard: p.bb, message: `${p.id}: ${r.error}`, holes: [] });
      continue;
    }
    const [a, b] = r.holes;
    if (r.holes.length === 2 && a.id !== b.id && a.net === b.net) {
      diagnostics.push({
        severity: 'error',
        part: p.id,
        breadboard: p.bb,
        message: `${p.id}: ${def.display_name} legs share a strip (${stripLabel(l, a)}). The part is shorted out; move one leg to another row.`,
        holes: l.holes.filter((h) => h.net === a.net).map((h) => h.id),
      });
    }
  }
  return { ok: diagnostics.every((d) => d.severity !== 'error'), diagnostics };
}
