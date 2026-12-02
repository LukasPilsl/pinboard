// Per-part outputs handed to a part's art: the engine's `part_outputs[id]` merged with the
// legacy eased `brightness` (the LED path), which wins when it is known.
export type PartOutputs = Record<string, Record<string, number>>;

const NONE: Record<string, number> = {};

export function mergeOutputs(partOutputs: PartOutputs, id: string, brightness: number | undefined, lit: boolean): Record<string, number> {
  const own = partOutputs[id] ?? NONE;
  return { ...own, brightness: brightness ?? own.brightness ?? (lit ? 1 : 0) };
}
