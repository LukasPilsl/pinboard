// Backend access for the virtual serial port (serial_ports.rs). Browser mode returns a mock
// that tests and screenshots preset via `window.__serialMock = { state, installed, port }`.
import { inTauri } from '../api';

export type PortState = 'unsupported' | 'blocked' | 'exposed' | 'installed' | 'needs_update' | 'not_installed';
export interface SerialStatus {
  state: PortState;
  installed: boolean;
  port: string | null;
  sketchbook: string | null;
  board: string | null;
  /** none = start screen, scratch = unsaved project, saved = project folder. */
  project: 'none' | 'scratch' | 'saved';
  message: string;
  /** Opt-in, default off: advertise Arduino's USB IDs so the Arduino IDE auto-selects the board. */
  identify_as_arduino: boolean;
}

type MockWin = { __serialMock?: Partial<SerialStatus> };

function mock(): SerialStatus {
  const m = (typeof window !== 'undefined' && (window as unknown as MockWin).__serialMock) || {};
  return {
    state: 'not_installed',
    installed: false,
    port: null,
    sketchbook: '~/Documents/Arduino',
    board: 'uno',
    project: 'scratch',
    message: '',
    identify_as_arduino: mockIdentify(),
    ...m,
  };
}

const IDENTIFY_KEY = 'pinboard.mock.identifyAsArduino';
/** Browser mode stands in for the backend setting file: localStorage, default off. */
function mockIdentify(): boolean {
  try {
    return localStorage.getItem(IDENTIFY_KEY) === '1';
  } catch {
    return false;
  }
}

async function inv<T>(cmd: string, fallback: () => T): Promise<T> {
  if (!inTauri()) return fallback();
  const { invoke } = await import('@tauri-apps/api/core');
  return invoke<T>(cmd);
}

async function invArgs<T>(cmd: string, args: Record<string, unknown>, fallback: () => T): Promise<T> {
  if (!inTauri()) return fallback();
  const { invoke } = await import('@tauri-apps/api/core');
  return invoke<T>(cmd, args);
}

export const serialStatus = () => inv<SerialStatus>('serial_port_status', mock);
export const serialInstall = () =>
  inv<string[]>('serial_port_install', () => {
    (window as unknown as MockWin).__serialMock = { ...mock(), installed: true, state: 'exposed', port: '/dev/ttys004', message: 'Restart the Arduino IDE once if it was already open, then pick Tools > Port > Pinboard virtual serial port' };
    return ['~/Documents/Arduino/hardware/pinboard/avr/platform.txt'];
  });
/** Turn "identify as an Arduino" on or off (persisted by the backend; the IDE needs a restart). */
export const serialSetIdentify = (enabled: boolean) =>
  invArgs<void>('serial_set_identify', { enabled }, () => {
    try {
      localStorage.setItem(IDENTIFY_KEY, enabled ? '1' : '0');
    } catch {
      /* mock only */
    }
    const w = window as unknown as MockWin;
    if (w.__serialMock) w.__serialMock = { ...w.__serialMock, identify_as_arduino: enabled };
  });
/** Tell the backend which unsaved scratch project is open (null: start screen) so the port can be exposed. */
export const serialScratchBoard = (board: string | null) => invArgs<void>('serial_scratch_board', { board }, () => undefined);
export const serialUninstall = () => inv<void>('serial_port_uninstall', () => undefined);

/** Short label for the status bar chip. */
export function chipLabel(s: SerialStatus): string {
  switch (s.state) {
    case 'exposed':
      return s.installed ? 'IDE port ready' : 'IDE port: install needed';
    case 'blocked':
      return 'IDE port hidden (Program mode)';
    case 'unsupported':
      return 'IDE port: needs com0com';
    case 'installed':
      return 'IDE port: open a project';
    case 'needs_update':
      return 'IDE port: update needed';
    default:
      return 'IDE port: not installed';
  }
}
