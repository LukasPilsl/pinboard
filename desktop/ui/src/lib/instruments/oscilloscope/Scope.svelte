<script lang="ts">
  // Oscilloscope panel: a 10 x 8 division screen (canvas), two channels with draggable probe tips,
  // time/div, volts/div, trigger and Run/Stop. Everything is measured against circuit GND.
  // The state machine lives in scope.svelte.ts; this file only draws and wires controls.
  import { onDestroy, onMount } from 'svelte';
  import { X } from '@lucide/svelte';
  import type { CircuitStore } from '../../circuit/store.svelte';
  import { startProbeDrag } from '../multimeter/drag';
  import { probes, type Which } from '../multimeter/probes.svelte';
  import { formatHz, formatTime, formatV, formatVdiv, TIME_DIVS, VOLT_DIVS, H_DIVS, V_DIVS } from './ranges';
  import { gridX, gridY, SCREEN_H, SCREEN_W, stepPath, voltsAt, yOf } from './plot';
  import { CHANNELS, scope, TRIG_AT, type Mode } from './scopeState.svelte';

  let { store }: { store: CircuitStore } = $props();
  let root: HTMLElement;
  let canvas: HTMLCanvasElement;
  /** Bumped when the theme attribute changes so the canvas re-reads its colours. */
  let themeTick = $state(0);

  onMount(() => {
    scope.store = store;
    probes.panelRect = () => document.querySelector('[data-testid="instrument-flyout"]')?.getBoundingClientRect() ?? root?.getBoundingClientRect() ?? null;
    const mo = new MutationObserver(() => themeTick++);
    mo.observe(document.documentElement, { attributes: true, attributeFilter: ['data-theme'] });
    return () => mo.disconnect();
  });
  onDestroy(() => {
    probes.panelRect = null;
  });
  // A tip whose part or hole vanished stops being recorded.
  $effect(() => {
    void JSON.stringify(scope.wanted);
    scope.sync();
  });

  const css = (name: string) => getComputedStyle(canvas).getPropertyValue(name).trim();
  const CH_VAR = ['--scope-ch1', '--scope-ch2'];

  function draw() {
    const dpr = window.devicePixelRatio || 1;
    const w = SCREEN_W;
    const h = SCREEN_H;
    if (canvas.width !== Math.round(w * dpr)) {
      canvas.width = Math.round(w * dpr);
      canvas.height = Math.round(h * dpr);
    }
    const g = canvas.getContext('2d');
    if (!g) return;
    g.setTransform(dpr, 0, 0, dpr, 0, 0);
    g.fillStyle = css('--scope-screen');
    g.fillRect(0, 0, w, h);
    // grid, one device pixel thick
    const px = 1 / dpr;
    g.lineWidth = px;
    for (let i = 0; i <= H_DIVS; i++) {
      g.strokeStyle = i === H_DIVS / 2 ? css('--scope-grid-strong') : css('--scope-grid');
      g.beginPath();
      g.moveTo(gridX(i), 0);
      g.lineTo(gridX(i), h);
      g.stroke();
    }
    for (let i = 0; i <= V_DIVS; i++) {
      g.strokeStyle = i === V_DIVS / 2 ? css('--scope-grid-strong') : css('--scope-grid');
      g.beginPath();
      g.moveTo(0, gridY(i));
      g.lineTo(w, gridY(i));
      g.stroke();
    }
    // minor ticks on the centre axes
    g.strokeStyle = css('--scope-grid-strong');
    for (let i = 0; i < H_DIVS * 5; i++) {
      const x = (i * w) / (H_DIVS * 5);
      g.beginPath();
      g.moveTo(x, h / 2 - 2);
      g.lineTo(x, h / 2 + 2);
      g.stroke();
    }
    for (let i = 0; i < V_DIVS * 5; i++) {
      const y = (i * h) / (V_DIVS * 5);
      g.beginPath();
      g.moveTo(w / 2 - 2, y);
      g.lineTo(w / 2 + 2, y);
      g.stroke();
    }
    const f = scope.frame;
    g.save();
    g.beginPath();
    g.rect(0, 0, w, h);
    g.clip();
    // trigger level line
    if (scope.active) {
      const c = scope.chans[scope.src];
      g.strokeStyle = css(CH_VAR[scope.src]);
      g.globalAlpha = 0.45;
      g.setLineDash([3, 4]);
      g.beginPath();
      const y = Math.round(yOf(scope.level, c.vdiv, c.pos)) + 0.5;
      g.moveTo(0, y);
      g.lineTo(w, y);
      g.stroke();
      g.setLineDash([]);
      g.globalAlpha = 1;
    }
    // traces
    g.lineWidth = 1.5;
    g.lineJoin = 'miter';
    g.lineCap = 'butt';
    CHANNELS.forEach((_, i) => {
      const c = scope.chans[i];
      const s = f?.chans[i];
      if (!c.en || !s || !f) return;
      const p = stepPath(s, f.left, f.span, c.vdiv, c.pos);
      g.strokeStyle = css(CH_VAR[i]);
      g.beginPath();
      let pen = false;
      for (let k = 0; k < p.length; k += 2) {
        if (Number.isNaN(p[k])) {
          pen = false;
          continue;
        }
        if (pen) g.lineTo(p[k], p[k + 1]);
        else g.moveTo(p[k], p[k + 1]);
        pen = true;
      }
      g.stroke();
    });
    // ground markers at the left edge and the trigger-point flag
    g.font = `600 10px ${css('--font-mono') || 'monospace'}`;
    g.textBaseline = 'middle';
    CHANNELS.forEach((_, i) => {
      const c = scope.chans[i];
      if (!c.en || !scope.placed(i)) return;
      const y = yOf(0, c.vdiv, c.pos);
      g.fillStyle = css(CH_VAR[i]);
      g.beginPath();
      g.moveTo(0, y - 5);
      g.lineTo(9, y);
      g.lineTo(0, y + 5);
      g.closePath();
      g.fill();
      g.fillStyle = css('--scope-screen');
      g.fillText(String(i + 1), 1.5, y + 0.5);
    });
    if (f?.triggered) {
      g.fillStyle = css(CH_VAR[scope.src]);
      const x = TRIG_AT * w;
      g.beginPath();
      g.moveTo(x - 4, 0);
      g.lineTo(x + 4, 0);
      g.lineTo(x, 6);
      g.closePath();
      g.fill();
    }
    // per-channel notes
    g.textBaseline = 'top';
    let row = 0;
    CHANNELS.forEach((_, i) => {
      const c = scope.chans[i];
      if (!c.en) return;
      let note = '';
      if (!scope.placed(i)) note = 'No probe';
      else if (scope.active && f?.chans[i] && f.chans[i]!.v.every((v) => v === null)) note = 'Open net';
      if (!note) return;
      g.fillStyle = css(CH_VAR[i]);
      g.font = `600 11px ${css('--font') || 'sans-serif'}`;
      g.fillText(`CH${i + 1}: ${note}`, 14, 6 + row * 15);
      row++;
    });
    g.restore();
  }
  $effect(() => {
    // Reactive reads: everything the picture depends on.
    void [scope.frame, scope.chans.map((c) => [c.en, c.vdiv, c.pos]), scope.level, scope.src, scope.timeDiv, scope.active, themeTick, probes.ch1, probes.ch2];
    scope.chans.forEach((_, i) => scope.placed(i));
    if (canvas) draw();
  });

  // ---- trigger marker ----
  const trigY = $derived(yOf(scope.level, scope.chans[scope.src].vdiv, scope.chans[scope.src].pos));
  const trigVisible = $derived(trigY >= 0 && trigY <= SCREEN_H);
  let dragging = false;
  function trigDown(e: PointerEvent) {
    if (e.button !== 0) return;
    dragging = true;
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    e.preventDefault();
  }
  function trigMove(e: PointerEvent) {
    if (!dragging) return;
    const r = canvas.getBoundingClientRect();
    const y = Math.min(SCREEN_H, Math.max(0, e.clientY - r.top));
    const c = scope.chans[scope.src];
    scope.setLevel(Math.round(voltsAt(y, c.vdiv, c.pos) * 1000) / 1000);
  }
  function trigUp() {
    dragging = false;
  }
  function trigKey(e: KeyboardEvent) {
    const c = scope.chans[scope.src];
    const step = c.vdiv / 10;
    if (e.key === 'ArrowUp') scope.setLevel(scope.level + step);
    else if (e.key === 'ArrowDown') scope.setLevel(scope.level - step);
    else return;
    e.preventDefault();
  }

  // ---- readouts ----
  const ro = $derived(scope.readout);
  const dash = '—';
  const tv = (v: number | undefined) => (v === undefined ? dash : formatV(v));
  const modes: { id: Mode; label: string }[] = [
    { id: 'auto', label: 'Auto' },
    { id: 'normal', label: 'Normal' },
    { id: 'single', label: 'Single' },
  ];
  const STATUS: Record<string, string> = { idle: 'No signal', stop: 'Stop', armed: 'Armed', trig: "Trig'd", auto: 'Auto', wait: 'Waiting' };

  // A tip whose part or hole is gone counts as not placed.
  const chip = (w: Which) => {
    const p = probes.get(w);
    const i = w === 'ch1' ? 0 : 1;
    return { p, ok: !!p && scope.placed(i) };
  };
  const num = (e: Event) => Number((e.currentTarget as HTMLInputElement).value);
</script>

<div class="osc" bind:this={root} data-testid="oscilloscope" data-status={scope.status} data-mode={scope.mode} data-run={scope.running}>
  <div class="screenwrap">
    <canvas bind:this={canvas} data-testid="scope-screen" aria-label="Oscilloscope screen, {H_DIVS} by {V_DIVS} divisions, {formatTime(scope.timeDiv)} per division" style:width="{SCREEN_W}px" style:height="{SCREEN_H}px"></canvas>
    {#if scope.active && trigVisible}
      <button
        class="trig"
        class:c2={scope.src === 1}
        style:top="{trigY - 7}px"
        role="slider"
        aria-label="Trigger level"
        aria-orientation="vertical"
        aria-valuemin={-50}
        aria-valuemax={50}
        aria-valuenow={Number(scope.level.toFixed(2))}
        aria-valuetext={formatV(scope.level)}
        title="Drag to set the trigger level"
        data-testid="scope-trig-marker"
        onpointerdown={trigDown}
        onpointermove={trigMove}
        onpointerup={trigUp}
        onpointercancel={trigUp}
        onkeydown={trigKey}
      ></button>
    {/if}
  </div>

  <div class="bar">
    <label class="fld">
      <span>Time/div</span>
      <select value={scope.timeDiv} data-testid="scope-timediv" onchange={(e) => scope.setTimeDiv(num(e))}>
        {#each TIME_DIVS as t (t)}<option value={t}>{formatTime(t)}</option>{/each}
      </select>
    </label>
    <span class="status s-{scope.status}" data-testid="scope-status" role="status">{STATUS[scope.status]}</span>
    <span class="ref" title="Every channel measures its tip against the board's GND net (0 V)." data-testid="scope-ref">ref: GND</span>
  </div>

  <div class="readouts" data-testid="scope-readouts" aria-label="Measurements of CH{scope.src + 1}" style:--src="var({scope.src === 0 ? '--scope-ch1' : '--scope-ch2'})">
    <div><i>Vpp</i><b data-testid="scope-vpp">{ro?.stats ? formatV(ro.stats.vpp) : dash}</b></div>
    <div><i>Vmax</i><b data-testid="scope-vmax">{tv(ro?.stats?.vmax)}</b></div>
    <div><i>Vmin</i><b data-testid="scope-vmin">{tv(ro?.stats?.vmin)}</b></div>
    <div><i>Freq</i><b data-testid="scope-freq">{ro?.timing?.freq ? formatHz(ro.timing.freq) : dash}</b></div>
    <div><i>Duty</i><b data-testid="scope-duty">{ro?.timing?.duty != null ? `${(ro.timing.duty * 100).toFixed(0)} %` : dash}</b></div>
  </div>

  <ul class="chans">
    {#each CHANNELS as w, i (w)}
      {@const c = scope.chans[i]}
      {@const k = chip(w)}
      <li class="ch c{i + 1}" class:off={!c.en}>
        <div class="r1">
          <button class="en" aria-pressed={c.en} title="{c.en ? 'Disable' : 'Enable'} CH{i + 1}" data-testid="scope-en-{i + 1}" onclick={() => scope.setEnabled(i, !c.en)}>CH{i + 1}</button>
          <button
            class="tip"
            class:out={k.ok}
            title="Drag onto a pin, hole or wire end"
            aria-label="CH{i + 1} probe tip: drag onto the canvas"
            data-testid="scope-chip-{i + 1}"
            onpointerdown={(e) => startProbeDrag(w, e)}><i>{i + 1}</i></button
          >
          <span class="where" data-testid="scope-chip-{i + 1}-node">{k.p ? (k.ok ? k.p.title : `${k.p.title} (missing)`) : 'In tray'}</span>
          {#if k.p}
            <button class="rm" title="Remove probe" aria-label="Remove CH{i + 1} probe" data-testid="scope-remove-{i + 1}" onclick={() => probes.remove(w)}><X size={14} strokeWidth={1.75} /></button>
          {/if}
        </div>
        <div class="r2">
          <label class="fld">
            <span>V/div</span>
            <select value={c.vdiv} data-testid="scope-vdiv-{i + 1}" onchange={(e) => scope.setVdiv(i, num(e))}>
              {#each VOLT_DIVS as v (v)}<option value={v}>{formatVdiv(v)}</option>{/each}
            </select>
          </label>
          <label class="fld grow">
            <span>Pos</span>
            <input type="range" min="-4" max="4" step="0.05" value={c.pos} data-testid="scope-pos-{i + 1}" aria-label="CH{i + 1} vertical position" oninput={(e) => scope.setPos(i, num(e))} />
          </label>
        </div>
      </li>
    {/each}
  </ul>

  <div class="trg">
    <span class="lbl">Trigger</span>
    <label class="fld">
      <span class="sr">Source</span>
      <select value={scope.src} data-testid="scope-trig-src" aria-label="Trigger source" onchange={(e) => scope.setSrc(num(e) as 0 | 1)}>
        <option value={0}>CH1</option>
        <option value={1}>CH2</option>
      </select>
    </label>
    <label class="fld">
      <span class="sr">Edge</span>
      <select value={scope.edge} data-testid="scope-trig-edge" aria-label="Trigger edge" onchange={(e) => scope.setEdge((e.currentTarget as HTMLSelectElement).value as 'rising' | 'falling')}>
        <option value="rising">Rising</option>
        <option value="falling">Falling</option>
      </select>
    </label>
    <label class="fld">
      <span class="sr">Level</span>
      <input class="lvl" type="number" step="0.1" value={Number(scope.level.toFixed(2))} data-testid="scope-trig-level" aria-label="Trigger level in volts" onchange={(e) => scope.setLevel(num(e))} />
      <span class="u">V</span>
    </label>
  </div>

  <div class="ctl">
    <div class="seg" role="radiogroup" aria-label="Trigger mode">
      {#each modes as m (m.id)}
        <button role="radio" aria-checked={scope.mode === m.id} class:on={scope.mode === m.id} data-testid="scope-mode-{m.id}" onclick={() => (m.id === 'single' && scope.mode === 'single' ? scope.arm() : scope.setMode(m.id))}>{m.label}</button>
      {/each}
    </div>
    {#if scope.mode === 'single'}
      <button class="btn" data-testid="scope-arm" onclick={() => scope.arm()}>Arm</button>
    {/if}
    <button class="btn run" class:stopped={!scope.running} aria-pressed={!scope.running} data-testid="scope-run" onclick={() => scope.toggleRun()}>{scope.running ? 'Stop' : 'Run'}</button>
  </div>

  <p class="foot" data-testid="scope-foot" title="The time axis is simulation time: a 1 kHz square wave is 1 ms per period at any speed. The speed slider (0.01x to 10x) only changes how fast simulation time passes against the wall clock, not what the scope shows.">
    Time axis: simulation time, independent of the speed slider.
  </p>
</div>

{#if probes.drag && (probes.drag.which === 'ch1' || probes.drag.which === 'ch2')}
  <div class="ghost {probes.drag.which}" style:left="{probes.drag.x}px" style:top="{probes.drag.y}px" data-testid="probe-ghost"><i>{probes.drag.which === 'ch1' ? '1' : '2'}</i></div>
{/if}

<style>
  .osc {
    display: flex;
    flex-direction: column;
    gap: var(--sp-2);
  }
  .screenwrap {
    position: relative;
    width: 340px;
    height: 220px;
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-sm);
    box-sizing: content-box;
    overflow: hidden;
    background: var(--scope-screen);
  }
  canvas {
    display: block;
  }
  .trig {
    position: absolute;
    right: 0;
    width: 14px;
    height: 14px;
    padding: 0;
    border: 0;
    background: var(--scope-ch1);
    clip-path: polygon(100% 0, 100% 100%, 0 50%);
    cursor: ns-resize;
    touch-action: none;
  }
  .trig.c2 {
    background: var(--scope-ch2);
  }
  .trig:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 1px;
  }
  .bar,
  .trg,
  .ctl,
  .r1,
  .r2 {
    display: flex;
    align-items: center;
    gap: var(--sp-2);
  }
  .bar {
    justify-content: space-between;
  }
  .fld {
    display: inline-flex;
    align-items: center;
    gap: var(--sp-1);
    font-size: var(--fs-sm);
    color: var(--text-2);
  }
  .fld.grow {
    flex: 1;
  }
  .fld.grow input {
    flex: 1;
    min-width: 0;
  }
  .sr {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
  }
  select,
  .lvl {
    height: var(--ctl-h);
    padding: 0 6px;
    background: var(--field);
    color: var(--text);
    border: 0;
    border-radius: var(--radius-md);
    font: inherit;
    font-size: var(--fs-md);
  }
  .lvl {
    width: 64px;
    font-family: var(--font-mono);
  }
  .u {
    color: var(--text-3);
  }
  .status {
    padding: 2px 8px;
    border-radius: var(--radius-pill);
    background: var(--field);
    font-size: var(--fs-xs);
    font-weight: 600;
    color: var(--text-2);
  }
  .status.s-trig {
    color: var(--success);
  }
  .status.s-armed {
    color: var(--warn);
  }
  .ref {
    font-size: var(--fs-xs);
    color: var(--text-3);
    font-family: var(--font-mono);
  }
  .readouts {
    display: grid;
    grid-template-columns: repeat(5, 1fr);
    gap: 1px;
    background: var(--surface);
    border-radius: var(--radius-md);
    overflow: hidden;
  }
  .readouts div {
    display: flex;
    flex-direction: column;
    padding: 3px 6px;
    background: var(--field);
    min-width: 0;
  }
  .readouts i {
    font-style: normal;
    font-size: var(--fs-xs);
    color: var(--text-3);
  }
  .readouts b {
    font: 600 var(--fs-md) var(--font-mono);
    font-variant-numeric: tabular-nums;
    color: var(--src);
    filter: brightness(0.82);
    white-space: nowrap;
  }
  :global(:root[data-theme='dark']) .readouts b {
    filter: none;
  }
  .chans {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: var(--sp-2);
  }
  .ch {
    --pc: var(--scope-ch1);
    display: flex;
    flex-direction: column;
    gap: var(--sp-1);
    padding: var(--sp-2);
    background: var(--surface-2);
    box-shadow: inset 3px 0 0 var(--pc);
    border-radius: var(--radius-md);
  }
  .ch.c2 {
    --pc: var(--scope-ch2);
  }
  .ch.off {
    opacity: 0.6;
  }
  .en {
    height: 22px;
    padding: 0 10px;
    background: var(--field);
    border-radius: var(--radius-pill);
    font-size: var(--fs-sm);
    font-weight: 600;
    color: var(--text-2);
  }
  .en[aria-pressed='true'] {
    background: var(--pc);
    color: #101317;
  }
  .tip,
  .ghost {
    --pc: var(--scope-ch1);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    flex: none;
    width: 40px;
    height: 22px;
    border-radius: var(--radius-pill);
    background: var(--pc);
    box-shadow: 0 0 0 1px var(--border-strong);
    color: #101317;
    touch-action: none;
  }
  .c2 .tip,
  .ghost.ch2 {
    --pc: var(--scope-ch2);
  }
  .tip {
    cursor: grab;
  }
  /* Placed on the canvas: stays fully opaque (a faded fill looked washed out in the light theme); the
     adjacent location label says where it is. */
  .tip.out {
    opacity: 1;
  }
  .tip i,
  .ghost i {
    font-style: normal;
    font-weight: 700;
    font-size: 14px;
    line-height: 1;
  }
  .ghost {
    position: fixed;
    z-index: 100;
    transform: translate(-50%, -50%);
    pointer-events: none;
    box-shadow: var(--shadow-pop);
  }
  .where {
    flex: 1;
    min-width: 0;
    font-size: var(--fs-md);
    color: var(--text);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .rm {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 22px;
    height: 22px;
    border-radius: var(--radius-sm);
    color: var(--text-2);
  }
  .rm:hover {
    background: var(--surface-hover);
    color: var(--text);
  }
  .lbl {
    font-size: var(--fs-sm);
    font-weight: 600;
    color: var(--text-2);
  }
  .trg {
    flex-wrap: nowrap;
  }
  .ctl {
    justify-content: space-between;
  }
  .seg {
    display: inline-flex;
    background: var(--field);
    border-radius: var(--radius-md);
    overflow: hidden;
  }
  .seg button {
    height: var(--ctl-h);
    padding: 0 10px;
    font-size: var(--fs-md);
    color: var(--text-2);
  }
  .seg button.on {
    background: var(--accent-soft);
    color: var(--accent);
    font-weight: 600;
  }
  .btn {
    height: var(--ctl-h);
    padding: 0 12px;
    background: var(--field);
    border-radius: var(--radius-md);
    font-size: var(--fs-md);
    color: var(--text);
  }
  .btn:hover {
    background: var(--field-hover);
  }
  .btn.run.stopped {
    background: var(--accent);
    color: var(--accent-text);
  }
  .foot {
    margin: 0;
    font-size: var(--fs-xs);
    color: var(--text-3);
  }
  /* Short windows: tighter spacing and no footnote so the controls fit without scrolling where possible
     (the fold-out scrolls its body otherwise). */
  @media (max-height: 700px) {
    .osc {
      gap: var(--sp-1);
    }
    .chans {
      gap: var(--sp-1);
    }
    .ch {
      padding: var(--sp-1) var(--sp-2);
      gap: 2px;
    }
    .foot {
      display: none;
    }
  }
</style>
