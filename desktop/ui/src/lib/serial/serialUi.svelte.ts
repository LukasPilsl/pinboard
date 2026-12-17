// Shared UI state for the Arduino IDE connection: one open flag, one status, one hint flag.
// The status-bar item, the top-bar button and the first-launch hint all drive the same panel.
import { serialStatus, type SerialStatus } from './serialApi';

const HINT_KEY = 'pinboard.ideHintDismissed';

function hintSeen(): boolean {
  try {
    return localStorage.getItem(HINT_KEY) === '1';
  } catch {
    return false;
  }
}

export const serialUi = $state<{ open: boolean; st: SerialStatus | null; hintDismissed: boolean }>({
  open: false,
  st: null,
  hintDismissed: hintSeen(),
});

export async function refreshSerial() {
  try {
    serialUi.st = await serialStatus();
  } catch {
    /* the panel shows errors from its own actions */
  }
}

export function toggleSerialPanel() {
  serialUi.open = !serialUi.open;
  if (serialUi.open) dismissHint();
}

export function openSerialPanel() {
  serialUi.open = true;
  dismissHint();
}

export function dismissHint() {
  serialUi.hintDismissed = true;
  try {
    localStorage.setItem(HINT_KEY, '1');
  } catch {
    /* private window: the hint simply shows again next launch */
  }
}
