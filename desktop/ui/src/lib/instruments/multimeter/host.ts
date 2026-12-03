// The canvas registers itself here so a probe drag that started in the flyout (or on a marker) can
// ask "what is under this screen point?" with the same snapping the wire tool uses.
import type { Target } from '../../circuit/wires';

export interface ProbeHost {
  /** Screen point (client px) inside the canvas element. */
  contains(clientX: number, clientY: number): boolean;
  /** Nearest board pin / breadboard hole / part pin within the wire snap radius, else null. */
  targetAt(clientX: number, clientY: number): Target | null;
}

let host: ProbeHost | null = null;
export const setProbeHost = (h: ProbeHost | null) => (host = h);
export const getProbeHost = () => host;
