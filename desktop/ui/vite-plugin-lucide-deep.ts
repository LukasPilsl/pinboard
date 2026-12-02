import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import path from 'node:path';
import type { Plugin } from 'vite';

// `import { X } from '@lucide/svelte'` pulls the whole ~1500 icon barrel (about 29 s to load in
// vitest). This plugin rewrites those named imports into deep imports
// (`import X from '@lucide/svelte/icons/<file>'`) so source files keep the readable barrel form.

const BARREL = '@lucide/svelte';
const IMPORT_RE = /import\s*\{([^}]*)\}\s*from\s*(['"])@lucide\/svelte\2\s*;?/g;

let cache: Map<string, string> | undefined;

/** Icon export name -> deep subpath (e.g. Grid3x3 -> "icons/grid-3x3"). */
function iconMap(): Map<string, string> {
  if (cache) return cache;
  const require = createRequire(import.meta.url);
  const dist = path.dirname(require.resolve(BARREL));
  const map = new Map<string, string>();
  const re = /export \{\s*(?:\/\*[\s\S]*?\*\/\s*)?default as (\w+) \} from '(?:\.\.\/icons\/|\.\/)([^']+?)(?:\.svelte|\.js)';/g;
  for (const file of ['icons/index.js', 'aliases/aliases.js', 'aliases/prefixed.js', 'aliases/suffixed.js']) {
    let text = '';
    try {
      text = readFileSync(path.join(dist, file), 'utf8');
    } catch {
      continue;
    }
    for (const m of text.matchAll(re)) if (!map.has(m[1])) map.set(m[1], `icons/${m[2]}`);
  }
  cache = map;
  return map;
}

export function rewriteLucideImports(code: string): string {
  if (!code.includes(BARREL)) return code;
  const map = iconMap();
  return code.replace(IMPORT_RE, (whole, specs: string) => {
    const out: string[] = [];
    const keep: string[] = [];
    for (const raw of specs.split(',')) {
      const spec = raw.trim();
      if (!spec) continue;
      const m = /^(?:type\s+)?(\w+)(?:\s+as\s+(\w+))?$/.exec(spec);
      const target = m && !spec.startsWith('type ') ? map.get(m[1]) : undefined;
      if (m && target) out.push(`import ${m[2] ?? m[1]} from '${BARREL}/${target}';`);
      else keep.push(spec);
    }
    if (keep.length) out.push(`import { ${keep.join(', ')} } from '${BARREL}';`);
    return out.join(' ');
  });
}

export function lucideDeepImports(): Plugin {
  return {
    name: 'pinboard:lucide-deep-imports',
    enforce: 'pre',
    transform(code, id) {
      const file = id.split('?')[0];
      if (!/\.(svelte|ts|js)$/.test(file) || file.includes('node_modules')) return null;
      const next = rewriteLucideImports(code);
      return next === code ? null : { code: next, map: null };
    },
  };
}
