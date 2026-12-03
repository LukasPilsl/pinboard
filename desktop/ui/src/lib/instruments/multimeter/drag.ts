// Pointer plumbing for probe drags: window listeners from pointer-down (on a tray chip or a canvas
// marker) to pointer-up, driving `probes.startDrag / moveDrag / endDrag`. Esc cancels.
import { probes, type Which } from './probes.svelte';

export function startProbeDrag(which: Which, e: PointerEvent) {
  if (e.button !== 0) return;
  e.preventDefault();
  e.stopPropagation(); // the canvas must not start a pan / selection under a marker
  probes.startDrag(which, e.clientX, e.clientY);
  const move = (ev: PointerEvent) => probes.moveDrag(ev.clientX, ev.clientY);
  const done = () => {
    window.removeEventListener('pointermove', move);
    window.removeEventListener('pointerup', up);
    window.removeEventListener('pointercancel', cancel);
    window.removeEventListener('keydown', key, true);
  };
  const up = (ev: PointerEvent) => {
    done();
    probes.endDrag(ev.clientX, ev.clientY);
  };
  const cancel = () => {
    done();
    probes.cancelDrag();
  };
  const key = (ev: KeyboardEvent) => {
    if (ev.key === 'Escape') {
      ev.stopPropagation();
      cancel();
    }
  };
  window.addEventListener('pointermove', move);
  window.addEventListener('pointerup', up);
  window.addEventListener('pointercancel', cancel);
  window.addEventListener('keydown', key, true);
}
