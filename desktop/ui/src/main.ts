import '@fontsource-variable/inter';
import './styles/tokens.css';
import './styles/base.css';
import { mount } from 'svelte';
import App from './App.svelte';

// Esc must only cancel in-app actions. Left unhandled, it reaches AppKit (cancelOperation:) and
// exits macOS native full screen, so always mark it handled. Listeners still see the event.
window.addEventListener('keydown', (e) => e.key === 'Escape' && e.preventDefault(), true);

// Forward frontend errors to the backend log (only written when PINBOARD_SELFTEST is set).
if ('__TAURI_INTERNALS__' in window) {
  type Internals = { invoke(c: string, a: object): Promise<unknown> };
  const send = (level: string, message: string) => {
    const t = (window as unknown as { __TAURI_INTERNALS__: Internals }).__TAURI_INTERNALS__;
    void t.invoke('log_frontend', { level, message }).catch(() => {});
  };
  const fmt = (a: unknown): string => {
    if (a instanceof Error) return `${a.message}\n${a.stack ?? ''}`;
    if (typeof a === 'string') return a;
    try {
      return JSON.stringify(a);
    } catch {
      return String(a);
    }
  };
  const hook = () => {
    for (const level of ['error', 'warn'] as const) {
      const orig = console[level].bind(console);
      console[level] = (...args: unknown[]) => {
        orig(...args);
        send(level, args.map(fmt).join(' '));
      };
    }
    window.addEventListener('error', (e) => send('onerror', `${e.message} @ ${e.filename}:${e.lineno}`));
    window.addEventListener('unhandledrejection', (e) => send('unhandledrejection', fmt(e.reason)));
  };
  // Only hook when the self-test is active (selftest_info is null otherwise).
  const t = (window as unknown as { __TAURI_INTERNALS__: Internals }).__TAURI_INTERNALS__;
  void t.invoke('selftest_info', {}).then((i) => i && hook()).catch(() => {});
}

export default mount(App, { target: document.getElementById('app')! });
