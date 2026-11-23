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
