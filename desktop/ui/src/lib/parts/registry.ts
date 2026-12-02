// Finds a part's art module by file name. Dropping `src/lib/parts/<id>.svelte` is all it takes to
// register a part: no other file lists the parts. Lookup order: component name, behavior type, Fallback.
import { Cable, Component as PartIcon, Grid3x3 } from '@lucide/svelte';
import type { Component } from 'svelte';
import type { ComponentDef } from '../circuit/types';
import * as FallbackModule from './Fallback.svelte';
import type { ArtProps, PartMeta, PartModule } from './types';

const FALLBACK_ID = 'Fallback';

export interface Registry {
  /** Registered ids (file names without `.svelte`, Fallback excluded). */
  ids: string[];
  art(def: ComponentDef): Component<ArtProps>;
  meta(def: ComponentDef): PartMeta;
  /** True when a module (not the Fallback) draws this part. */
  has(def: ComponentDef): boolean;
}

/** Build a registry from `{ './led.svelte': module }` (the shape `import.meta.glob` returns). */
export function createRegistry(modules: Record<string, PartModule>, fallback: PartModule): Registry {
  const byId = new Map<string, PartModule>();
  for (const [path, mod] of Object.entries(modules)) {
    const id = path.replace(/^.*\//, '').replace(/\.svelte$/, '');
    if (id !== FALLBACK_ID) byId.set(id, mod);
  }
  const find = (def: ComponentDef) => byId.get(def.name) ?? byId.get(def.behavior.type);
  return {
    ids: [...byId.keys()].sort(),
    art: (def) => (find(def) ?? fallback).default,
    meta: (def) => (find(def) ?? fallback).part ?? {},
    has: (def) => !!find(def),
  };
}

export const registry = createRegistry(import.meta.glob('./*.svelte', { eager: true }) as Record<string, PartModule>, FallbackModule as unknown as PartModule);

/** Palette icon for a category when the part's module gives none. */
const CATEGORY_ICON: Record<string, Component<any>> = { wiring: Cable, breadboard: Grid3x3 };
export const categoryIcon = (category: string): Component<any> => CATEGORY_ICON[category] ?? PartIcon;
