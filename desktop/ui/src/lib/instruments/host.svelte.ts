// Which instrument's flyout is open (one at a time). Lives for the app session, so reopening the
// multimeter restores its probes. Open/close hooks of the instrument run on every transition.
import { instrumentById } from './registry';

class InstrumentHost {
  openId = $state<string | null>(null);

  isOpen = (id: string) => this.openId === id;

  open(id: string) {
    if (this.openId === id || !instrumentById(id)) return;
    this.close();
    this.openId = id;
    instrumentById(id)?.onOpen?.();
  }
  close() {
    const id = this.openId;
    if (!id) return;
    this.openId = null;
    instrumentById(id)?.onClose?.();
  }
  toggle(id: string) {
    if (this.openId === id) this.close();
    else this.open(id);
  }
}

export const instrumentHost = new InstrumentHost();
