// What the multimeter shows, as a pure function of the probes and the latest snapshot.
import type { CoreNode, WireEnd } from '../../circuit/types';
import { endNode } from '../../circuit/wires';

/** Stable engine key of a probe's node: board pins by name (all `GND` pins are one node), holes by
 *  breadboard + hole id, part pins by part + pin. Equal keys read equal voltages. */
export const probeKey = (end: WireEnd): string => JSON.stringify(endNode(end));
export const probeNode = (end: WireEnd): CoreNode => endNode(end);

export type Reading =
  /** A probe is missing: `— —`, "Place both probes". */
  | { state: 'prompt' }
  /** Both placed but nothing to read yet: no simulation, or the engine has not answered. */
  | { state: 'wait'; why: 'no-sim' | 'pending' }
  /** A probe sits on a floating or unsolved net. */
  | { state: 'open' }
  | { state: 'value'; volts: number };

/** V(+) - V(-). `volts` is the snapshot's `probe_voltages` (null = open); `loaded` = a program is loaded. */
export function reading(
  plus: WireEnd | null,
  minus: WireEnd | null,
  volts: Record<string, number | null> | undefined,
  loaded: boolean,
): Reading {
  if (!plus || !minus) return { state: 'prompt' };
  if (!loaded) return { state: 'wait', why: 'no-sim' };
  const a = volts?.[probeKey(plus)];
  const b = volts?.[probeKey(minus)];
  if (a === undefined || b === undefined) return { state: 'wait', why: 'pending' };
  if (a === null || b === null) return { state: 'open' };
  return { state: 'value', volts: a - b };
}
