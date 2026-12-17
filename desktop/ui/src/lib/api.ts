import { parse } from 'smol-toml';
import type { BoardData } from './board';
import { mockSim } from './sim/mockSim';
import type { CheckResult, CircuitSpec, Part, WireEnd, ComponentDef, Layout, PlacementReq, PlacementResult, PresetInfo } from './circuit/types';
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
  /** Referential line shown under the name; "Arduino" only appears after "Compatible with". */
  compat?: string;
}

/** UI-layer product names (the brand-free names on the board art). board.toml and the backend keep their own names. */
const DISPLAY: Record<string, { name: string; compat: string }> = {
  uno: { name: 'Uno R3', compat: 'Compatible with Arduino Uno (ATmega328P)' },
  mega2560: { name: 'Mega 2560 R3', compat: 'Compatible with Arduino Mega 2560 (ATmega2560)' },
};

const MOCK_BOARDS: BoardInfo[] = [
  { id: 'uno', name: 'Arduino Uno', mcu: 'ATmega328P' },
  { id: 'mega2560', name: 'Arduino Mega 2560', mcu: 'ATmega2560' },
];

const withDisplay = (b: BoardInfo): BoardInfo => ({ ...b, ...(DISPLAY[b.id] ?? {}) });

export const inTauri = (): boolean =>
  typeof window !== 'undefined' && ('__TAURI_INTERNALS__' in window || '__TAURI__' in window);

async function call<T>(cmd: string, mock: T): Promise<T> {
  if (!inTauri()) return mock;
  const { invoke } = await import('@tauri-apps/api/core');
  return invoke<T>(cmd);
}

export const listBoards = async () => (await call<BoardInfo[]>('list_boards', MOCK_BOARDS)).map(withDisplay);
/** Product name for a board id (recent-project rows, dialogs); falls back to the id. */
export const boardDisplayName = (id: string): string => DISPLAY[id]?.name ?? id;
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

/** Invoke the Tauri command, or run `mock` in browser mode (no emulator; see sim/mockSim.ts). */
async function sim<T>(cmd: string, args: Record<string, unknown>, mock: () => T): Promise<T> {
  if (!inTauri()) return mock();
  const { invoke } = await import('@tauri-apps/api/core');
  return invoke<T>(cmd, args);
}
export const simLoadHex = (path: string, board?: string) =>
  sim<void>('sim_load_hex', { path, board: board ?? null }, () => mockSim.loadHex(path));
export const simRun = () => sim<void>('sim_run', {}, () => void (mockSim.running = mockSim.loaded));
export const simPause = () => sim<void>('sim_pause', {}, () => void (mockSim.running = false));
export const simStop = () =>
  sim<void>('sim_stop', {}, () => {
    mockSim.running = false;
    mockSim.reset();
    mockSim.emit();
  });
export const simReset = () => sim<void>('sim_reset', {}, () => mockSim.reset());
export const simSetSpeed = (speed: number) => {
  if (!Number.isFinite(speed) || speed < SPEED_MIN || speed > SPEED_MAX) {
    return Promise.reject(`speed must be within ${SPEED_MIN}..=${SPEED_MAX}`);
  }
  return sim<number>('sim_set_speed', { speed }, () => ((mockSim.speed = speed), speed));
};
export const simSerialSend = (usart: number, bytes: number[]) =>
  sim<void>('sim_serial_send', { usart, bytes }, () => mockSim.serialSend(bytes));
export const simApplySchematic = (schematic: unknown) =>
  sim<void>('sim_apply_schematic', { schematic }, () => mockSim.applySchematic(schematic));
/** One probed node: the caller's `key` (echoed in `probe_voltages`) and the core `Node` JSON. */
export interface ProbeRequest {
  key: string;
  node: unknown;
}
/** Tell the engine which nodes to report in `probe_voltages` (empty list = probing off). */
export const simProbeSet = (probes: ProbeRequest[]) =>
  sim<void>('sim_probe_set', { probes }, () => mockSim.setProbes(probes));
/** Oscilloscope: record these nodes over simulation time (empty list = off, buffers freed). */
export const simTraceSet = (probes: ProbeRequest[]) => sim<void>('sim_trace_set', { probes }, () => mockSim.setTrace(probes));
/** One traced node over a window: step points (each holds until the next), `v` null = open net. */
export interface TraceChannelData {
  key: string;
  t: number[];
  v: (number | null)[];
}
export interface TracePull {
  /** Bumped by every reset / load; times restart at 0 when it changes. */
  epoch: number;
  /** Simulation seconds recorded so far, and the start of the returned window. */
  t_end: number;
  t_start: number;
  /** `known` matched: nothing new, `channels` is empty. */
  unchanged: boolean;
  channels: TraceChannelData[];
}
/** The last `windowS` simulation seconds of every traced node, min/max-decimated to at most
 *  `2 * cols + 2` points each. `known` = the previous pull's epoch and `t_end`. */
export const simTracePull = (windowS: number, cols: number, known: { epoch: number; t: number } | null) =>
  sim<TracePull>('sim_trace_pull', { windowS, cols, knownEpoch: known?.epoch ?? null, knownT: known?.t ?? null }, () => mockSim.tracePull(windowS, cols, known));
/** Named input of a placed part (`pressed`, `position`, ...; see the part's `inputs`). */
export const simSetPartInput = (partId: string, input: string, value: number) =>
  sim<void>('sim_set_part_input', { partId, input, value }, () => mockSim.setPartInput(partId, input, value));

/** Starter circuit in the circuit store's model (see src-tauri/src/template_cmds.rs). */
export interface TemplateCircuit {
  preset: string;
  parts: { id: string; component: string; hole: string; rot: number; props: Part['props'] }[];
  wires: { a: WireEnd; b: WireEnd }[];
}
export interface TemplateInfo {
  id: string;
  name: string;
  hex_path: string;
  circuit: TemplateCircuit | null;
}
const MOCK_BLINK: TemplateCircuit = {
  preset: 'full',
  parts: [
    { id: 'led1', component: 'led', hole: 'b10', rot: 0, props: { color: 'red' } },
    { id: 'resistor1', component: 'resistor', hole: 'c11', rot: 0, props: { resistance_ohm: 220 } },
  ],
  wires: [
    { a: { kind: 'board', pin: 'D13' }, b: { kind: 'hole', bb: 0, hole: 'a10' } },
    { a: { kind: 'board', pin: 'GND' }, b: { kind: 'hole', bb: 0, hole: 'a15' } },
  ],
};
const MOCK_POT: TemplateCircuit = {
  preset: 'full',
  parts: [{ id: 'pot1', component: 'potentiometer', hole: 'b10', rot: 0, props: {} }],
  wires: [
    { a: { kind: 'board', pin: 'GND' }, b: { kind: 'hole', bb: 0, hole: 'a10' } },
    { a: { kind: 'board', pin: 'A0' }, b: { kind: 'hole', bb: 0, hole: 'a11' } },
    { a: { kind: 'board', pin: '5V' }, b: { kind: 'hole', bb: 0, hole: 'a12' } },
  ],
};
const MOCK_PWM: TemplateCircuit = {
  ...MOCK_BLINK,
  wires: [{ a: { kind: 'board', pin: 'D9' }, b: { kind: 'hole', bb: 0, hole: 'a10' } }, MOCK_BLINK.wires[1]],
};
export const templateLoad = (id: string, board: string) =>
  sim<TemplateInfo>('template_load', { id, board }, () => ({
    id,
    name: TEMPLATES.find((t) => t.id === id)?.name ?? id,
    hex_path: `/mock/firmware/out/${id}_${board}.hex`,
    circuit: id === 'blink_classic' ? MOCK_BLINK : id === 'adc_read' ? MOCK_POT : id === 'millis_pwm' ? MOCK_PWM : null,
  }));
export const dialogPickHex = () => call<string | null>('dialog_pick_hex', null);

type Unlisten = () => void;
async function listenEvent<T>(name: string, cb: (p: T) => void): Promise<Unlisten> {
  if (!inTauri()) return name === 'sim-snapshot' ? mockSim.subscribe(cb as unknown as (s: SimSnapshot) => void) : () => {};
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
  { id: 'blink_classic', name: 'Blink', hint: 'Toggle the built-in LED' },
  { id: 'adc_read', name: 'Analog read', hint: 'Read A0 and print it' },
  { id: 'millis_pwm', name: 'Millis and PWM', hint: 'Timer0 timing and fading' },
  { id: 'serial_hello', name: 'Serial hello', hint: 'Print over the serial port' },
];
