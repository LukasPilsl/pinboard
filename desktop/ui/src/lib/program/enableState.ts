// Program-mode enable state machine. `enabled` mirrors ProjectInfo.program_mode_enabled:
// null = never asked, true = Pinboard programs the virtual board, false = left to the Arduino IDE.
export type Enabled = boolean | null;

export interface ProgramView {
  /** The editor view is greyed out and inert. */
  greyed: boolean;
  /** The first-visit "Enable program mode for this project?" dialog is open. */
  dialog: boolean;
  /** The "Programming: On/Off" switch is shown. */
  showSwitch: boolean;
  /** The "Enable" banner shown while greyed and not asking. */
  showEnableBanner: boolean;
}

export function viewFor(enabled: Enabled): ProgramView {
  return {
    greyed: enabled !== true,
    dialog: enabled === null,
    showSwitch: enabled !== null,
    showEnableBanner: enabled === false,
  };
}

export type EnableAction = 'enable' | 'keep-disabled' | 'toggle';

export interface EnableResult {
  enabled: Enabled;
  /** Leave Program mode and go back to Build. */
  leave: boolean;
  /** Value to persist with set_program_mode_enabled, or undefined when nothing changes. */
  persist: Enabled | undefined;
}

export function reduce(enabled: Enabled, action: EnableAction): EnableResult {
  switch (action) {
    case 'enable':
      return { enabled: true, leave: false, persist: true };
    case 'keep-disabled':
      return { enabled: false, leave: true, persist: false };
    case 'toggle': {
      if (enabled === null) return { enabled, leave: false, persist: undefined };
      const next = !enabled;
      return { enabled: next, leave: false, persist: next };
    }
  }
}

export const DIALOG_TITLE = 'Enable program mode for this project?';
export const DIALOG_BODY =
  "Enabling lets Pinboard's internal programming own the virtual board: you edit, verify and upload sketches right here. " +
  'The virtual COM port is then NOT exposed to the Arduino IDE, because a COM port can only be used by one program. ' +
  'You can switch programming off again at any time to let the real Arduino IDE connect.';
