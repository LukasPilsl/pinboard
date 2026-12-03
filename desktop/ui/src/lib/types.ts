// Types mirroring the Tauri backend (desktop/src-tauri/src/{project_cmds,sim_cmds}.rs).
export type ControllerId = 'uno' | 'mega2560';

export interface ProjectInfo {
  path: string;
  dir: string;
  name: string;
  description: string;
  controller: ControllerId | string;
  speed: number;
  program_mode_enabled: boolean | null;
  program_owns_board: boolean;
}

export interface PinState {
  level: boolean;
  driven: boolean | null;
  /** Duty 0..1 while the MCU drives the pin with PWM. */
  pwm_duty?: number | null;
}

export interface LedState {
  id: string;
  brightness: number;
}

export interface BoardLeds {
  l: boolean;
  tx: boolean;
  rx: boolean;
  on: boolean;
}

export interface SerialChunk {
  usart: number;
  bytes: number[];
}

export interface SimSnapshot {
  loaded: boolean;
  running: boolean;
  cycles: number;
  sim_seconds: number;
  speed: number;
  pins: PinState[];
  leds: LedState[];
  board_leds: BoardLeds;
  serial: SerialChunk[];
  error: string | null;
  circuit_error: string | null;
  mcycles_per_s: number;
  /** Named outputs per part id (`rpm`, `sounding`, ...); parts without outputs are omitted. */
  part_outputs?: Record<string, Record<string, number>>;
  /** Voltage of every node requested with `sim_probe_set`, by the caller's key; `null` = open. */
  probe_voltages?: Record<string, number | null>;
}

export const SPEED_MIN = 0.01;
export const SPEED_MAX = 10;
