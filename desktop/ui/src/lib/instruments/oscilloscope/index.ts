import { Activity } from '@lucide/svelte';
import { registerInstrument } from '../registry';
import Scope from './Scope.svelte';
import { scope } from './scopeState.svelte';

// DC-coupled, two channels, all measured against circuit GND. Samples come from the engine's trace
// (`sim_trace_set` / `sim_trace_pull`), only while the fold-out is open and a tip is placed.
registerInstrument({
  id: 'oscilloscope',
  label: 'Oscilloscope',
  icon: Activity,
  panel: Scope,
  width: 372,
  order: 20,
  onOpen: () => scope.setOpen(true),
  onClose: () => scope.setOpen(false),
});
