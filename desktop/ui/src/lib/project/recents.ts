// Recent projects: the backend knows paths that still exist; the UI remembers controller and
// time per path (localStorage) so a vanished folder can still be listed, greyed out.
import { projectNameOf } from './validate';

export interface RecentMeta {
  path: string;
  controller: string;
  openedAt: number;
}
export interface RecentItem extends RecentMeta {
  name: string;
  missing: boolean;
}

/** Newest first; backend-only paths get unknown metadata; paths the backend dropped are missing. */
export function mergeRecents(local: RecentMeta[], existing: string[]): RecentItem[] {
  const have = new Set(existing);
  const byPath = new Set(local.map((m) => m.path));
  const all: RecentMeta[] = [...local];
  for (const p of existing) if (!byPath.has(p)) all.push({ path: p, controller: '', openedAt: 0 });
  return all
    .map((m) => ({ ...m, name: projectNameOf(m.path), missing: !have.has(m.path) }))
    .sort((a, b) => b.openedAt - a.openedAt);
}

export const touch = (list: RecentMeta[], m: RecentMeta): RecentMeta[] => [m, ...list.filter((x) => x.path !== m.path)].slice(0, 20);
export const forget = (list: RecentMeta[], path: string): RecentMeta[] => list.filter((x) => x.path !== path);

const KEY = 'pinboard.recents';
export function loadLocal(): RecentMeta[] {
  try {
    return JSON.parse(localStorage.getItem(KEY) ?? '[]');
  } catch {
    return [];
  }
}
export function saveLocal(list: RecentMeta[]) {
  try {
    localStorage.setItem(KEY, JSON.stringify(list));
  } catch {
    /* storage unavailable */
  }
}

export function ago(t: number, now = Date.now()): string {
  if (!t) return '';
  const m = Math.floor((now - t) / 60000);
  if (m < 1) return 'just now';
  if (m < 60) return `${m} min ago`;
  const h = Math.floor(m / 60);
  if (h < 24) return `${h} h ago`;
  const d = Math.floor(h / 24);
  return d < 30 ? `${d} d ago` : new Date(t).toLocaleDateString();
}
