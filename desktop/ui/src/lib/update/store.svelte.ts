import { inTauri } from '../api';
import { checkForUpdate, isReleaseUrl, type UpdateResult } from './check';

const KEY = 'pinboard.updateCheck';
/** Browser/dev mode makes no network call unless a test or developer sets this flag. */
const WEB_FLAG = 'pinboard.updateCheck.web';

function readBool(key: string, dflt: boolean): boolean {
  try {
    const v = localStorage.getItem(key);
    return v === null ? dflt : v === '1';
  } catch {
    return dflt;
  }
}

class UpdateStore {
  enabled = $state(readBool(KEY, true));
  result = $state<UpdateResult | null>(null);
  checking = $state(false);
  dismissed = $state(false);
  private started = false;
  private pending: Promise<UpdateResult> | null = null;

  /** Real app, or browser mode with the opt-in flag (Playwright mocks the GitHub API). */
  get available(): boolean {
    return inTauri() || readBool(WEB_FLAG, false);
  }

  setEnabled(on: boolean) {
    this.enabled = on;
    try {
      localStorage.setItem(KEY, on ? '1' : '0');
    } catch {
      /* not persisted */
    }
  }

  /** Once per launch, ~3 s after start, never blocks the UI. No call when the setting is off. */
  startup() {
    if (this.started || !this.enabled || !this.available) return;
    this.started = true;
    setTimeout(() => void this.check(), 3000);
  }

  /** Cached in memory: a good answer is reused; only the About button re-asks after an error (`force`). */
  check(force = false): Promise<UpdateResult> {
    if (this.pending) return this.pending;
    if (this.result && this.result.kind !== 'error' && !force) return Promise.resolve(this.result);
    this.checking = true;
    this.pending = checkForUpdate(__APP_VERSION__).then((r) => {
      this.result = r;
      this.checking = false;
      this.pending = null;
      return r;
    });
    return this.pending;
  }

  get pill(): { version: string; url: string } | null {
    return this.result?.kind === 'update' && !this.dismissed ? this.result : null;
  }
}

export const updates = new UpdateStore();

export async function openRelease(url: string) {
  if (!isReleaseUrl(url)) return;
  if (inTauri()) {
    const { invoke } = await import('@tauri-apps/api/core');
    await invoke('open_release_page', { url });
  } else {
    window.open(url, '_blank', 'noopener,noreferrer');
  }
}
