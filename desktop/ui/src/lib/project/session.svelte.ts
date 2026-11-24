// The open project (or unsaved scratch project), its dirty state and every project action.
// UI pieces (menu, start screen, dialogs, Shell) talk to this singleton; the backend calls live in api.ts.
import { serialScratchBoard } from '../serial/serialApi';
import {
  listBoards,
  projectCreate,
  projectOpen,
  projectRecent,
  projectRename,
  projectListSources,
  schematicLoad,
  schematicSave,
  sourceRead,
  sourceWrite,
  type BoardInfo,
} from '../api';
import type { ProjectInfo } from '../types';
import { initialDoc, isDirty, reduceDoc, saveAction, windowTitle, type Doc } from './docState';
import { forget, loadLocal, mergeRecents, saveLocal, touch, type RecentItem } from './recents';

export type Dialog =
  | { kind: 'save' | 'saveas' | 'rename' }
  | { kind: 'confirm'; then: () => void | Promise<void>; verb: string };

const msg = (e: unknown) => (e instanceof Error ? e.message : String(e));

class Session {
  board = $state<BoardInfo | null>(null);
  /** null while the project is an unsaved scratch project. */
  info = $state<ProjectInfo | null>(null);
  /** Bumped per opened project so Shell remounts with fresh stores. */
  key = $state(0);
  /** Raw schematic JSON the next Shell should load. */
  initial: unknown = null;
  doc = $state<Doc>(initialDoc);
  dialog = $state<Dialog | null>(null);
  error = $state<string | null>(null);
  recents = $state<RecentItem[]>([]);
  /** Registered by Shell: the circuit as engine `Project` JSON. */
  snapshot: () => unknown = () => ({});

  name = $derived(this.info?.name ?? 'Untitled');
  dirty = $derived(isDirty(this.doc));
  title = $derived(this.board ? windowTitle(this.name, this.doc) : 'Pinboard');
  scratch = $derived(this.board !== null && this.info === null);

  // ---- recents ----
  async refreshRecents() {
    this.recents = mergeRecents(loadLocal(), await projectRecent().catch(() => []));
  }
  private remember(i: ProjectInfo) {
    saveLocal(touch(loadLocal(), { path: i.path, controller: i.controller, openedAt: Date.now() }));
  }
  async removeRecent(path: string) {
    saveLocal(forget(loadLocal(), path));
    await this.refreshRecents();
  }

  // ---- shell registration ----
  /** Shell finished loading the circuit: `json` is the clean baseline. */
  attach(json: string, snapshot: () => unknown) {
    this.snapshot = snapshot;
    this.doc = reduceDoc(this.doc, { type: 'loaded', json, scratch: this.info === null });
  }
  edited(json: string) {
    this.doc = reduceDoc(this.doc, { type: 'edited', json });
  }

  // ---- navigation (always through guard when work could be lost) ----
  startScratch(b: BoardInfo) {
    this.error = null;
    this.info = null;
    this.initial = null;
    this.board = b;
    this.key++;
    void serialScratchBoard(b.id).catch(() => {});
  }
  /** Back to the start screen. */
  home() {
    void serialScratchBoard(null).catch(() => {});
    this.board = null;
    this.info = null;
    this.dialog = null;
    void this.refreshRecents();
  }
  /** Runs `then` now, or after the Save / Discard choice when there are unsaved changes. */
  guard(then: () => void | Promise<void>, verb = 'leaving', force = false) {
    if (this.board && (this.dirty || force)) this.dialog = { kind: 'confirm', then, verb };
    else void then();
  }
  async confirm(choice: 'save' | 'discard' | 'cancel') {
    const d = this.dialog;
    if (d?.kind !== 'confirm') return;
    if (choice === 'cancel') return this.closeDialog();
    this.dialog = null;
    if (choice === 'save') {
      if (this.scratch) {
        // Needs a location: open the Save dialog and continue afterwards.
        this.dialog = { kind: 'save' };
        this.afterSave = d.then;
        return;
      }
      if (!(await this.save())) return;
    }
    await d.then();
  }
  private afterSave: (() => void | Promise<void>) | null = null;

  async openProject(path: string): Promise<boolean> {
    try {
      const info = await projectOpen(path);
      const boards = await listBoards();
      const board = boards.find((b) => b.id === info.controller);
      if (!board) throw new Error(`unknown controller '${info.controller}'`);
      this.initial = await schematicLoad();
      this.remember(info);
      this.error = null;
      this.info = info;
      this.board = board;
      this.key++;
      return true;
    } catch (e) {
      this.error = msg(e);
      await this.refreshRecents();
      return false;
    }
  }
  /** Open-with-native-dialog. */
  async pickAndOpen(dialogPick: () => Promise<string | null>) {
    const path = await dialogPick();
    if (path) await this.openProject(path);
  }

  // ---- saving ----
  /** Cmd+S. Returns true when the project is on disk afterwards. */
  async save(): Promise<boolean> {
    if (!this.board) return false;
    if (saveAction(this.doc) === 'dialog') {
      this.dialog = { kind: 'save' };
      return false;
    }
    try {
      await schematicSave(this.snapshot());
      this.doc = reduceDoc(this.doc, { type: 'saved' });
      this.error = null;
      return true;
    } catch (e) {
      this.error = `Could not save: ${msg(e)}`;
      return false;
    }
  }
  /** Save dialog (new scratch project) and Save as (copy of a saved one). Returns an error text or null. */
  async commitSave(name: string, description: string, location: string): Promise<string | null> {
    const board = this.board;
    if (!board) return 'No project is open.';
    const copying = this.info !== null;
    try {
      // Save as: read the sources before the backend switches to the new folder.
      const sources: [string, string][] = [];
      if (copying) {
        for (const p of await projectListSources().catch(() => [])) sources.push([p, await sourceRead(p)]);
      }
      const info = await projectCreate(location, name, description, board.id);
      for (const [p, text] of sources) {
        // The new sketch is named after the project; the main .ino follows the folder name.
        const target = this.info && p === `${this.info.name}.ino` ? `${name}.ino` : p;
        await sourceWrite(target, text);
      }
      await schematicSave(this.snapshot());
      this.info = info;
      this.doc = reduceDoc(this.doc, { type: 'saved' });
      this.remember(info);
      this.error = null;
      this.dialog = null;
      const next = this.afterSave;
      this.afterSave = null;
      await next?.();
      return null;
    } catch (e) {
      return msg(e);
    }
  }
  async commitRename(name: string): Promise<string | null> {
    if (!this.info) return 'Save the project first.';
    const old = this.info.path;
    try {
      const info = await projectRename(name);
      saveLocal(forget(loadLocal(), old));
      this.remember(info);
      this.info = info;
      this.dialog = null;
      return null;
    } catch (e) {
      return msg(e);
    }
  }

  closeDialog() {
    this.dialog = null;
    this.afterSave = null;
  }

  // ---- menu / shortcut entry points ----
  newProject = () => this.guard(() => this.home(), 'starting a new project');
  openDialog = (pick: () => Promise<string | null>) => this.guard(() => this.pickAndOpen(pick), 'opening another project');
  openRecent = (path: string) => this.guard(async () => void (await this.openProject(path)), 'opening another project');
  saveAs = () => (this.board ? void (this.dialog = { kind: 'saveas' }) : undefined);
  rename = () => (this.info ? void (this.dialog = { kind: 'rename' }) : undefined);
  backToStart = () => this.guard(() => this.home());
}

export const session = new Session();
