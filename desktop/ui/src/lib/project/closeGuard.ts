// Window close guard: Tauri does not reliably fire beforeunload, so closing goes through
// onCloseRequested -> Save / Don't save / Cancel (session.guard) -> destroy.
export interface CloseWindow {
  onCloseRequested(h: (e: { preventDefault(): void }) => void | Promise<void>): Promise<() => void>;
  destroy(): Promise<void>;
}
export interface CloseSession {
  board: unknown;
  dirty: boolean;
  guard(then: () => void | Promise<void>, verb?: string, force?: boolean): void;
}

export function registerCloseGuard(win: CloseWindow, session: CloseSession, hasUnsaved: () => boolean) {
  return win.onCloseRequested(async (e) => {
    if (session.board && (session.dirty || hasUnsaved())) {
      e.preventDefault();
      session.guard(() => win.destroy(), 'closing', true);
    }
  });
}
