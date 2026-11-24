type Theme = 'light' | 'dark';

function initial(): Theme {
  try {
    const s = localStorage.getItem('pinboard.theme');
    if (s === 'light' || s === 'dark') return s;
  } catch {}
  return window.matchMedia?.('(prefers-color-scheme: dark)').matches ? 'dark' : 'light';
}

export const theme = $state<{ value: Theme }>({ value: initial() });

export function applyTheme() {
  document.documentElement.dataset.theme = theme.value;
  try {
    localStorage.setItem('pinboard.theme', theme.value);
  } catch {}
  // Keep the native window chrome (macOS title bar) in step with the in-app theme.
  if ('__TAURI_INTERNALS__' in window) {
    import('@tauri-apps/api/window').then((w) => w.getCurrentWindow().setTheme(theme.value)).catch(() => {});
  }
}

export function toggleTheme() {
  theme.value = theme.value === 'light' ? 'dark' : 'light';
  applyTheme();
}
