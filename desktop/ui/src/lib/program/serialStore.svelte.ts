// Shared serial state: fed by the simulator's serial bytes, read by the Monitor and Plotter.
import { onSimSnapshot, simSerialSend } from '../api';
import { LineBuffer, outgoingBytes, PlotData, type LineEnding } from './serial';

const MAX_LINES = 2000;

class SerialStore {
  lines = $state<string[]>([]);
  partial = $state('');
  version = $state(0); // bumps whenever the plot data changes
  plot = new PlotData();
  ending = $state<LineEnding>('cr');
  autoscroll = $state(true);
  connected = $state(false);
  private buf = new LineBuffer();
  private started = false;

  start() {
    if (this.started) return;
    this.started = true;
    let running: boolean | null = null;
    onSimSnapshot((s) => {
      // Connected follows the run state; only written on change so test hooks can override it.
      const now = s.loaded && s.running && !s.error;
      if (now !== running) this.connected = running = now;
      for (const c of s.serial) if (c.usart === 0) this.feed(c.bytes, s.sim_seconds);
    });
  }

  feed(bytes: number[], simSeconds?: number) {
    const done = this.buf.push(bytes);
    if (done.length) {
      const next = this.lines.concat(done);
      this.lines = next.length > MAX_LINES ? next.slice(next.length - MAX_LINES) : next;
    }
    this.partial = this.buf.partial;
    // The plotter has its own line splitter, fed with the raw bytes.
    if (this.plot.feed(bytes, simSeconds)) this.version++;
  }

  /** Test/dev hook and mock-mode feed. */
  feedText(text: string) {
    this.feed(Array.from(new TextEncoder().encode(text)));
  }

  clear() {
    this.lines = [];
    this.partial = '';
    this.buf = new LineBuffer();
    this.plot.clear();
    this.version++;
  }

  send(text: string) {
    return simSerialSend(0, outgoingBytes(text, this.ending));
  }
}

export const serial = new SerialStore();
