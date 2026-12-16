import { compareVersions } from './semver';

export const REPO_URL = 'https://github.com/LukasPilsl/pinboard';
export const RELEASES_API = 'https://api.github.com/repos/LukasPilsl/pinboard/releases?per_page=10';

export type UpdateResult =
  | { kind: 'current' }
  | { kind: 'update'; version: string; url: string }
  | { kind: 'error' };

interface Release {
  tag_name?: unknown;
  html_url?: unknown;
  draft?: unknown;
}

/** Only https://github.com/LukasPilsl/pinboard (and below) may be opened (owner/repo case-insensitive). */
export function isReleaseUrl(url: string): boolean {
  try {
    const u = new URL(url);
    if (u.protocol !== 'https:' || u.hostname !== 'github.com' || u.port || u.username || u.password) return false;
    const p = u.pathname.toLowerCase();
    return p === '/lukaspilsl/pinboard' || p.startsWith('/lukaspilsl/pinboard/');
  } catch {
    return false;
  }
}

/** Newest non-draft release (pre-releases included) with a valid version; null for an empty or unusable list. */
export function newestRelease(list: unknown): { version: string; url: string } | null {
  if (!Array.isArray(list)) return null;
  let best: { version: string; url: string } | null = null;
  for (const r of list as Release[]) {
    if (!r || typeof r !== 'object' || r.draft === true || typeof r.tag_name !== 'string') continue;
    const version = r.tag_name.replace(/^v/, '');
    if (compareVersions(version, '0.0.0') === null) continue;
    if (best && compareVersions(version, best.version) !== 1) continue;
    const url = typeof r.html_url === 'string' && isReleaseUrl(r.html_url) ? r.html_url : `${REPO_URL}/releases/tag/${encodeURIComponent(r.tag_name)}`;
    best = { version, url };
  }
  return best;
}

/** One GitHub request, 5 s timeout, no credentials. Any failure (offline, 403 rate limit, bad JSON) is `error`. */
export async function checkForUpdate(current: string, fetchFn: typeof fetch = fetch, timeoutMs = 5000): Promise<UpdateResult> {
  const ctl = new AbortController();
  const timer = setTimeout(() => ctl.abort(), timeoutMs);
  try {
    const res = await fetchFn(RELEASES_API, {
      headers: { Accept: 'application/vnd.github+json' },
      credentials: 'omit',
      signal: ctl.signal,
    });
    if (!res.ok) return { kind: 'error' };
    const newest = newestRelease(await res.json());
    if (!newest) return { kind: 'error' };
    return compareVersions(newest.version, current) === 1 ? { kind: 'update', ...newest } : { kind: 'current' };
  } catch {
    return { kind: 'error' };
  } finally {
    clearTimeout(timer);
  }
}
