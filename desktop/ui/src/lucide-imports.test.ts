import { describe, expect, it } from 'vitest';
import { readdirSync, readFileSync, statSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { rewriteLucideImports } from '../vite-plugin-lucide-deep';

const src = path.dirname(fileURLToPath(import.meta.url));
const self = fileURLToPath(import.meta.url);

function* walk(dir: string): Generator<string> {
  for (const name of readdirSync(dir)) {
    const p = path.join(dir, name);
    if (statSync(p).isDirectory()) yield* walk(p);
    else if (/\.(svelte|ts)$/.test(name)) yield p;
  }
}

describe('lucide deep imports', () => {
  it('rewrites barrel named imports to deep imports', () => {
    const out = rewriteLucideImports(`import { Grid3x3, Home as H } from '@lucide/svelte';`);
    expect(out).toContain(`import Grid3x3 from '@lucide/svelte/icons/grid-3x3';`);
    expect(out).toContain(`import H from '@lucide/svelte/icons/home';`);
    expect(out).not.toMatch(/from '@lucide\/svelte'/);
  });

  it('leaves no source file importing the barrel after rewriting', () => {
    const bad: string[] = [];
    for (const file of walk(src)) {
      if (file === self) continue;
      const out = rewriteLucideImports(readFileSync(file, 'utf8'));
      if (/from\s*['"]@lucide\/svelte['"]/.test(out)) bad.push(path.relative(src, file));
    }
    expect(bad, 'unmapped lucide icon names (typo or non-icon export)').toEqual([]);
  });
});
