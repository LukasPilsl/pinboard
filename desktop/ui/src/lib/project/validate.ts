// Project name and location rules, mirroring the backend (docs/project-format.md).
const RESERVED = /^(con|prn|aux|nul|com[1-9]|lpt[1-9])$/i;

/** Error message for an invalid project name, or null when valid. */
export function validateName(name: string): string | null {
  if (!name) return 'Enter a name.';
  if (name.length > 63) return 'Use 63 characters or fewer.';
  if (!/^[A-Za-z0-9_-]+$/.test(name)) return 'Use only letters, digits, _ and - (no spaces).';
  if (name.startsWith('-')) return 'The name cannot start with -.';
  if (RESERVED.test(name)) return `"${name}" is a reserved name on Windows.`;
  return null;
}

export const joinPath = (parent: string, ...rest: string[]) => {
  const sep = parent.includes('\\') && !parent.includes('/') ? '\\' : '/';
  return [parent.replace(/[\\/]+$/, ''), ...rest].join(sep);
};

/** `<Location>/<Name>/<Name>.pinboard` (what Save will create). */
export const previewPath = (location: string, name: string) => joinPath(location, name || '<Name>', `${name || '<Name>'}.pinboard`);

export interface SaveForm {
  name: string;
  location: string;
}
/** First blocking problem of the Save form (name first, then location), or null. */
export function validateForm(f: SaveForm): { field: 'name' | 'location'; message: string } | null {
  const n = validateName(f.name);
  if (n) return { field: 'name', message: n };
  if (!f.location.trim()) return { field: 'location', message: 'Choose where to create the project folder.' };
  return null;
}

export const baseName = (p: string) => p.split(/[\\/]/).filter(Boolean).pop() ?? p;
export const projectNameOf = (path: string) => baseName(path).replace(/\.pinboard$/i, '');
export const parentOf = (p: string) => p.replace(/[\\/][^\\/]*$/, '') || '/';
