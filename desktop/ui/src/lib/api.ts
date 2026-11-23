import { parse } from 'smol-toml';
import type { BoardData } from './board';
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
