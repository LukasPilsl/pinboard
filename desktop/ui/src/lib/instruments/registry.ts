// Instrument registry: each instrument (multimeter, later the oscilloscope) is one module that
// calls `registerInstrument` once. The rail and the flyout are driven only by this list, so adding
// an instrument means one new folder plus one import line in `all.ts`.
import type { Component } from 'svelte';
import type { CircuitStore } from '../circuit/store.svelte';

export interface Instrument {
  /** Stable id: `data-testid="instrument-<id>"`, the open/closed state key. */
  id: string;
  /** Tooltip, aria-label and flyout title. */
  label: string;
  /** lucide icon component. */
  icon: Component<any>;
  /** Flyout body. Mounted only while the instrument is open. */
  panel: Component<{ store: CircuitStore }>;
  /** Flyout width in px (default 244); the oscilloscope screen needs more. */
  width?: number;
  /** Rail position (ascending). */
  order?: number;
  /** The flyout opened: start querying the engine, show canvas overlays. */
  onOpen?: () => void;
  /** The flyout closed: stop querying the engine, hide canvas overlays. */
  onClose?: () => void;
}

const list: Instrument[] = [];

/** Add (or replace, by id) an instrument. Call at module load. */
export function registerInstrument(i: Instrument): void {
  const at = list.findIndex((x) => x.id === i.id);
  if (at >= 0) list[at] = i;
  else list.push(i);
  list.sort((a, b) => (a.order ?? 100) - (b.order ?? 100));
}

export const instruments = (): readonly Instrument[] => list;
export const instrumentById = (id: string | null): Instrument | undefined => (id ? list.find((i) => i.id === id) : undefined);
