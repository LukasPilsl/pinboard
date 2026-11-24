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
import { joinPath, parentOf, validateName } from './project/validate';
import { SPEED_MAX, SPEED_MIN } from './types';

async function invokeArgs<T>(cmd: string, args: Record<string, unknown>, mock: T): Promise<T> {
  if (!inTauri()) return mock;
  const { invoke } = await import('@tauri-apps/api/core');
  return invoke<T>(cmd, args);
}

// Browser mode: an in-memory fake file system (reset on reload) so every project flow works without Tauri.
interface FakeProject {
  info: ProjectInfo;
  schematic: unknown;
}
const fake = {
  projects: new Map<string, FakeProject>(),
  recent: [] as string[],
  current: null as FakeProject | null,
};
/** Test hooks (Playwright): make a project folder vanish, or answer the native dialogs. */
(globalThis as any).__pbFs = {
  remove: (path: string) => fake.projects.delete(path),
  pickFolder: '/Users/demo/Pinboard',
  pickProject: null as string | null,
};
const fakeFail = (m: string) => Promise.reject(m);
const fakeAdopt = (p: FakeProject) => {
  fake.current = p;
  fake.recent = [p.info.path, ...fake.recent.filter((x) => x !== p.info.path)];
  return p.info;
};

export const projectCreate = (parent: string, name: string, description: string, controller: string): Promise<ProjectInfo> => {
  if (inTauri()) return invokeArgs('project_create', { parent, name, description, controller }, null as never);
  const bad = validateName(name);
  if (bad) return fakeFail(bad);
  const dir = joinPath(parent, name);
  const path = joinPath(dir, `${name}.pinboard`);
  if ([...fake.projects.keys()].some((k) => k.startsWith(`${dir}/`))) return fakeFail(`the folder ${dir} already exists`);
  const info: ProjectInfo = { path, dir, name, description, controller, speed: 1, program_mode_enabled: null, program_owns_board: false };
  const p = { info, schematic: {} };
  fake.projects.set(path, p);
  return Promise.resolve(fakeAdopt(p));
};
export const projectOpen = (path: string): Promise<ProjectInfo> => {
  if (inTauri()) return invokeArgs('project_open', { path }, null as never);
  const p = fake.projects.get(path) ?? [...fake.projects.values()].find((x) => x.info.dir === path);
  return p ? Promise.resolve(fakeAdopt(p)) : fakeFail(`no project found at ${path}`);
};
export const projectSave = (): Promise<ProjectInfo> =>
  inTauri() ? call('project_save', null as never) : fake.current ? Promise.resolve(fake.current.info) : fakeFail('no project open');
export const projectRename = (newName: string): Promise<ProjectInfo> => {
  if (inTauri()) return invokeArgs('project_rename', { newName }, null as never);
  const cur = fake.current;
  const bad = validateName(newName);
  if (!cur) return fakeFail('no project open');
  if (bad) return fakeFail(bad);
  fake.projects.delete(cur.info.path);
  const dir = joinPath(parentOf(cur.info.dir), newName);
  cur.info = { ...cur.info, name: newName, dir, path: joinPath(dir, `${newName}.pinboard`) };
  fake.projects.set(cur.info.path, cur);
  fake.recent = fake.recent.filter((x) => fake.projects.has(x));
  return Promise.resolve(fakeAdopt(cur));
};
export const projectRecent = () => call<string[]>('project_recent', null as never).then((r) => r ?? fake.recent.filter((p) => fake.projects.has(p)));
export const projectCurrent = (): Promise<ProjectInfo | null> => (inTauri() ? call<ProjectInfo | null>('project_current', null) : Promise.resolve(fake.current?.info ?? null));
/** Failure of an OS-handed open that happened before the UI listened; cleared once read. */
export const takeStartupError = () => call<string | null>('take_startup_error', null);
export const projectListSources = () => call<string[]>('project_list_sources', ['Blinky.ino']);
export const sourceRead = (path: string) => invokeArgs<string>('source_read', { path }, 'void setup() {}\nvoid loop() {}\n');
export const sourceWrite = (path: string, text: string) => invokeArgs<void>('source_write', { path, text }, undefined);
export const schematicLoad = (): Promise<unknown> => (inTauri() ? call<unknown>('schematic_load', {}) : Promise.resolve(fake.current?.schematic ?? {}));
export const schematicSave = (schematic: unknown): Promise<void> => {
  if (fake.current && !inTauri()) fake.current.schematic = JSON.parse(JSON.stringify(schematic));
  return invokeArgs<void>('schematic_save', { schematic }, undefined);
};
export const setProgramModeEnabled = (enabled: boolean | null): Promise<ProjectInfo> => {
  if (inTauri()) return invokeArgs('set_program_mode_enabled', { enabled }, null as never);
  if (!fake.current) return fakeFail('no project open');
  fake.current.info = { ...fake.current.info, program_mode_enabled: enabled, program_owns_board: enabled ?? false };
  return Promise.resolve(fake.current.info);
};
export const programOwnsBoard = () => call<boolean>('program_owns_board', false);
export const dialogPickFolder = () => call<string | null>('dialog_pick_folder', null).then((r) => (inTauri() ? r : (globalThis as any).__pbFs.pickFolder));
export const dialogPickProject = () => call<string | null>('dialog_pick_project', null).then((r) => (inTauri() ? r : (globalThis as any).__pbFs.pickProject));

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
