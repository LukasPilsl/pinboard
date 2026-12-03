import { Gauge } from '@lucide/svelte';
import { registerInstrument } from '../registry';
import Multimeter from './Multimeter.svelte';
import { probes } from './probes.svelte';

// DC voltmeter only: no current (needs a series break) and no resistance mode.
registerInstrument({
  id: 'multimeter',
  label: 'Multimeter',
  icon: Gauge,
  panel: Multimeter,
  order: 10,
  onOpen: () => probes.setActive(true),
  onClose: () => probes.setActive(false),
});
