// Backend access for Program mode (toolchain_cmds.rs). Browser mode returns mocks.
import { inTauri } from '../api';

export interface Diag {
  severity: 'error' | 'warning' | 'note';
  file: string | null;
  line: number | null;
  col: number | null;
  message: string;
}
export interface SizeInfo {
  program_bytes: number;
  max_program_bytes: number;
  data_bytes: number;
  max_data_bytes: number;
}
export type SetupIssue = 'cli_missing' | 'core_missing';

export interface CompileEvent {
  kind: 'started' | 'line' | 'finished';
  upload: boolean;
  stream: 'stdout' | 'stderr' | null;
  text: string | null;
  ok: boolean | null;
  error: string | null;
  setup: SetupIssue | null;
  diagnostics: Diag[];
  size: SizeInfo | null;
  uploaded: boolean;
}

export interface ToolchainStatus {
  cli_found: boolean;
  cli_path: string | null;
  version: string | null;
  core_installed: boolean;
  setup: SetupIssue | null;
  help: string[];
  install_cmd: string;
}

const MOCK_STATUS: ToolchainStatus = {
  cli_found: false,
  cli_path: null,
  version: null,
  core_installed: false,
  setup: 'cli_missing',
  help: [
    'Pinboard compiles sketches with arduino-cli, which it did not find.',
    '1. Install the Arduino IDE 2 (it ships arduino-cli), or install arduino-cli.',
    '2. Or point the environment variable PINBOARD_ARDUINO_CLI at the arduino-cli executable.',
    '3. Press Re-check.',
  ],
  install_cmd: 'arduino-cli core install arduino:avr',
};

export async function toolchainStatus(): Promise<ToolchainStatus> {
  if (!inTauri()) return MOCK_STATUS;
  const { invoke } = await import('@tauri-apps/api/core');
  return invoke<ToolchainStatus>('toolchain_status');
}

type Listener = (e: CompileEvent) => void;
const mockListeners = new Set<Listener>();
const ev = (p: Partial<CompileEvent>): CompileEvent => ({
  kind: 'line', upload: false, stream: null, text: null, ok: null, error: null, setup: null,
  diagnostics: [], size: null, uploaded: false, ...p,
});

/** Starts a verify/upload build. Rejects with the refusal message; progress arrives as events. */
export async function programBuild(upload: boolean): Promise<void> {
  if (!inTauri()) {
    // Browser mode: the same refusal a machine without arduino-cli gets.
    queueMicrotask(() => {
      mockListeners.forEach((l) => l(ev({ kind: 'started', upload })));
      mockListeners.forEach((l) =>
        l(ev({ kind: 'finished', upload, ok: false, setup: 'cli_missing', error: 'arduino-cli not found. Install the Arduino IDE 2.x or set PINBOARD_ARDUINO_CLI.' })),
      );
    });
    return;
  }
  const { invoke } = await import('@tauri-apps/api/core');
  await invoke('program_build', { upload });
}

export async function onCompileEvent(cb: Listener): Promise<() => void> {
  if (!inTauri()) {
    mockListeners.add(cb);
    return () => void mockListeners.delete(cb);
  }
  const { listen } = await import('@tauri-apps/api/event');
  return listen<CompileEvent>('compile-event', (e) => cb(e.payload));
}

/** Browser-mode preset for screenshots/dev: `window.__pinboardMock = { program_mode_enabled, files }`. */
export interface BrowserMock {
  program_mode_enabled?: boolean | null;
  files?: Record<string, string>;
}
export const browserMock = (): BrowserMock =>
  (typeof window !== 'undefined' && (window as unknown as { __pinboardMock?: BrowserMock }).__pinboardMock) || {};
