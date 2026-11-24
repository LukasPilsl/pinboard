import { parse } from 'smol-toml';
import type { BoardData } from './board';
import type { CheckResult, CircuitSpec, ComponentDef, Layout, PlacementReq, PlacementResult, PresetInfo } from './circuit/types';
import { mockCircuitCheck, mockComponents, mockLayout, mockPlacementCheck, mockPresets } from './circuit/mock';
import unoToml from '@boards/uno/board.toml?raw';
import unoArt from '@boards/uno/art.json?raw';
import megaToml from '@boards/mega2560/board.toml?raw';
import megaArt from '@boards/mega2560/art.json?raw';

// Backend access. In plain browser mode (no Tauri runtime) falls back to mocks.
export interface BoardInfo {
  id: string;
  name: string;
  mcu: string;
}

const MOCK_BOARDS: BoardInfo[] = [
  { id: 'uno', name: 'Arduino Uno', mcu: 'ATmega328P' },
  { id: 'mega2560', name: 'Arduino Mega 2560', mcu: 'ATmega2560' },
];

export const inTauri = (): boolean =>
  typeof window !== 'undefined' && ('__TAURI_INTERNALS__' in window || '__TAURI__' in window);

async function call<T>(cmd: string, mock: T): Promise<T> {
  if (!inTauri()) return mock;
  const { invoke } = await import('@tauri-apps/api/core');
  return invoke<T>(cmd);
}

export const listBoards = () => call<BoardInfo[]>('list_boards', MOCK_BOARDS);
export const ping = () => call<string>('ping', 'pong');

const RAW: Record<string, [string, string]> = { uno: [unoToml, unoArt], mega2560: [megaToml, megaArt] };

function mockBoard(id: string): BoardData {
  const raw = RAW[id];
  if (!raw) throw new Error(`unknown board '${id}'`);
  return { id, board: parse(raw[0]) as unknown as BoardData['board'], art: JSON.parse(raw[1]) };
}

/** Board data + vector art. Tauri embeds the same files; browser mode reads them from ../../boards. */
export async function getBoard(id: string): Promise<BoardData> {
  if (!inTauri()) return mockBoard(id);
  const { invoke } = await import('@tauri-apps/api/core');
  return invoke<BoardData>('get_board', { id });
}
// ---- Project and simulation backend (see docs/desktop-backend.md) ----
import type { ProjectInfo, SimSnapshot } from './types';
import { SPEED_MAX, SPEED_MIN } from './types';

async function invokeArgs<T>(cmd: string, args: Record<string, unknown>, mock: T): Promise<T> {
  if (!inTauri()) return mock;
  const { invoke } = await import('@tauri-apps/api/core');
  return invoke<T>(cmd, args);
}

const mockProject: ProjectInfo = {
  path: '/mock/Blinky/Blinky.pinboard',
  dir: '/mock/Blinky',
  name: 'Blinky',
  description: '',
  controller: 'uno',
  speed: 1,
  program_mode_enabled: null,
  program_owns_board: false,
};

export const projectCreate = (parent: string, name: string, description: string, controller: string) =>
  invokeArgs<ProjectInfo>('project_create', { parent, name, description, controller }, { ...mockProject, name, description, controller });
export const projectOpen = (path: string) => invokeArgs<ProjectInfo>('project_open', { path }, mockProject);
export const projectSave = () => call<ProjectInfo>('project_save', mockProject);
export const projectRename = (newName: string) => invokeArgs<ProjectInfo>('project_rename', { newName }, { ...mockProject, name: newName });
export const projectRecent = () => call<string[]>('project_recent', []);
export const projectCurrent = () => call<ProjectInfo | null>('project_current', null);
/** Failure of an OS-handed open that happened before the UI listened; cleared once read. */
export const takeStartupError = () => call<string | null>('take_startup_error', null);
export const projectListSources = () => call<string[]>('project_list_sources', ['Blinky.ino']);
export const sourceRead = (path: string) => invokeArgs<string>('source_read', { path }, 'void setup() {}\nvoid loop() {}\n');
export const sourceWrite = (path: string, text: string) => invokeArgs<void>('source_write', { path, text }, undefined);
export const schematicLoad = () => call<unknown>('schematic_load', {});
export const schematicSave = (schematic: unknown) => invokeArgs<void>('schematic_save', { schematic }, undefined);
export const setProgramModeEnabled = (enabled: boolean | null) =>
  invokeArgs<ProjectInfo>('set_program_mode_enabled', { enabled }, { ...mockProject, program_mode_enabled: enabled, program_owns_board: enabled ?? false });
export const programOwnsBoard = () => call<boolean>('program_owns_board', false);
export const dialogPickFolder = () => call<string | null>('dialog_pick_folder', null);
export const dialogPickProject = () => call<string | null>('dialog_pick_project', null);

export const simLoadHex = (path: string, board?: string) => invokeArgs<void>('sim_load_hex', { path, board: board ?? null }, undefined);
export const simRun = () => call<void>('sim_run', undefined);
export const simStop = () => call<void>('sim_stop', undefined);
export const simReset = () => call<void>('sim_reset', undefined);
export const simSetSpeed = (speed: number) => {
  if (!Number.isFinite(speed) || speed < SPEED_MIN || speed > SPEED_MAX) {
    return Promise.reject(`speed must be within ${SPEED_MIN}..=${SPEED_MAX}`);
  }
  return invokeArgs<number>('sim_set_speed', { speed }, speed);
};
export const simSerialSend = (usart: number, bytes: number[]) => invokeArgs<void>('sim_serial_send', { usart, bytes }, undefined);
export const simApplySchematic = (schematic: unknown) => invokeArgs<void>('sim_apply_schematic', { schematic }, undefined);

type Unlisten = () => void;
async function listenEvent<T>(name: string, cb: (p: T) => void): Promise<Unlisten> {
  if (!inTauri()) return () => {};
  const { listen } = await import('@tauri-apps/api/event');
  return listen<T>(name, (e) => cb(e.payload));
}
/** ~30 Hz simulation snapshots. */
export const onSimSnapshot = (cb: (s: SimSnapshot) => void) => listenEvent<SimSnapshot>('sim-snapshot', cb);
/** Emitted when the OS opens a `.pinboard` file (double-click / CLI argument). */
export const onProjectOpened = (cb: (p: ProjectInfo) => void) => listenEvent<ProjectInfo>('project-opened', cb);
export const onProjectOpenFailed = (cb: (err: string) => void) => listenEvent<string>('project-open-failed', cb);

// ---- circuit commands (src-tauri/src/circuit_cmds.rs); browser mode uses circuit/mock.ts ----
async function invokeCmd<T>(cmd: string, args: Record<string, unknown>): Promise<T> {
  const { invoke } = await import('@tauri-apps/api/core');
  return invoke<T>(cmd, args);
}
export const breadboardPresets = async (): Promise<PresetInfo[]> =>
  inTauri() ? invokeCmd('breadboard_presets', {}) : mockPresets();
export const breadboardLayout = async (preset: string): Promise<Layout> =>
  inTauri() ? invokeCmd('breadboard_layout', { preset }) : mockLayout(preset);
export const componentLibrary = async (): Promise<ComponentDef[]> =>
  inTauri() ? invokeCmd('component_library', {}) : mockComponents();
export const circuitCheck = async (spec: CircuitSpec): Promise<CheckResult> =>
  inTauri() ? invokeCmd('circuit_check', { spec }) : mockCircuitCheck(spec);
export const placementCheck = async (req: PlacementReq): Promise<PlacementResult> =>
  inTauri() ? invokeCmd('placement_check', { req }) : mockPlacementCheck(req);

/** Starter templates (stub: names and descriptions from firmware/; loading is not wired yet). */
export interface Template {
  id: string;
  name: string;
  hint: string;
}
export const TEMPLATES: Template[] = [
  { id: 'blink', name: 'Blink', hint: 'Toggle the built-in LED' },
  { id: 'adc_read', name: 'Analog read', hint: 'Read A0 and print it' },
  { id: 'millis_pwm', name: 'Millis and PWM', hint: 'Timer0 timing and fading' },
  { id: 'serial_hello', name: 'Serial hello', hint: 'Print over the serial port' },
];
