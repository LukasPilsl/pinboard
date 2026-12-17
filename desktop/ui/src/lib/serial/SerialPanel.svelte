<script lang="ts">
  import { onMount } from 'svelte';
  import { X } from '@lucide/svelte';
  import { serialInstall, serialUninstall, serialSetIdentify } from './serialApi';
  import { serialUi, refreshSerial } from './serialUi.svelte';
  import { session } from '../project/session.svelte';
  import { setProgramModeEnabled } from '../api';

  const st = $derived(serialUi.st);
  let busy = $state(false);
  let err = $state<string | null>(null);
  let wrote = $state<string[]>([]);
  let restartNote = $state(false);
  let panelEl = $state<HTMLElement | null>(null);

  async function setIdentify(on: boolean) {
    await act(() => serialSetIdentify(on));
    if (!err) restartNote = true;
  }

  onMount(() => {
    refreshSerial();
    const t = setInterval(refreshSerial, 2000);
    return () => clearInterval(t);
  });
  // Re-read right after the project or its Program mode flag changes.
  $effect(() => {
    void session.info?.program_mode_enabled;
    void session.info?.path;
    refreshSerial();
  });

  async function act(f: () => Promise<unknown>) {
    busy = true;
    err = null;
    try {
      const r = await f();
      if (Array.isArray(r)) wrote = r as string[];
    } catch (e) {
      err = String(e);
    }
    busy = false;
    await refreshSerial();
  }
  async function leaveProgramMode() {
    try {
      session.info = await setProgramModeEnabled(false);
    } catch (e) {
      err = String(e);
    }
    await refreshSerial();
  }
  function close(refocus = true) {
    serialUi.open = false;
    if (refocus) document.querySelector<HTMLElement>('[data-serial-trigger]')?.focus();
  }
  function onkey(e: KeyboardEvent) {
    if (serialUi.open && e.key === 'Escape') {
      e.stopPropagation();
      close();
    }
  }
  function ondown(e: PointerEvent) {
    if (!serialUi.open) return;
    const t = e.target as Element | null;
    if (panelEl?.contains(t) || t?.closest('[data-serial-trigger]')) return;
    close(false);
  }
  $effect(() => {
    if (serialUi.open) panelEl?.focus();
  });
  const mega = $derived(st?.board === 'mega2560');
  const ideBoard = $derived(mega ? 'Arduino Mega or Mega 2560' : 'Arduino Uno');
</script>

<svelte:window onkeydown={onkey} onpointerdown={ondown} />

{#if st && serialUi.open}
  <div class="panel" bind:this={panelEl} tabindex="-1" data-testid="serial-panel" role="dialog" aria-label="Arduino IDE connection">
    <header>
      <h3>Arduino IDE connection</h3>
      <button class="x" aria-label="Close Arduino IDE connection" onclick={() => close()}><X size={14} /></button>
    </header>
    <div class="scroll">
      <p class="lead">Build and test here, then connect the Arduino IDE 2.x to the simulated board: it shows up as a normal port and Upload programs it.</p>
      {#if st.state === 'unsupported'}
        <section>
          <h4>Status</h4>
          <p class="status" data-testid="serial-message" data-state="unsupported">Not available on Windows yet.</p>
          <p>Windows needs a com0com virtual port pair. Install com0com, then pick one port of the pair in the IDE. See docs/serial-ports.md.</p>
        </section>
      {:else}
        <section>
          <h4>Status</h4>
          <p class="status" data-testid="serial-message" data-state={st.state}>{st.message}</p>
          {#if st.state === 'blocked'}
            <div class="row"><button data-testid="serial-leave-program" onclick={leaveProgramMode}>Turn Program mode off</button></div>
          {/if}
          {#if st.state === 'exposed' && st.port}
            <p>Virtual port, listed in the IDE under <b>Pinboard virtual serial port</b>:</p>
            <code class="block" data-testid="serial-port">{st.port}</code>
            {#if st.project === 'scratch'}<p class="hint">This is an unsaved project. The port is live now and uploads run in the simulator; save the project when you want to keep it.</p>{/if}
          {/if}
        </section>

        <section>
          <h4>Connect</h4>
          <ol class="steps">
            <li>Keep Pinboard open with a project loaded (Program mode off).</li>
            <li>In the Arduino IDE, choose <b>Tools &gt; Port</b> and select <b>{st.port ?? 'the Pinboard virtual serial port'}</b>.</li>
            <li data-testid="serial-next">{#if st.identify_as_arduino}The IDE lists the board as Arduino {mega ? 'Mega 2560' : 'Uno'}.{:else}Pick {ideBoard} under <b>Tools &gt; Board</b> once.{/if}</li>
          </ol>
        </section>

        <section>
          <h4>Install</h4>
          {#if st.state === 'needs_update'}
            <p>Pinboard adds its Serial Monitor helper to the connection you installed earlier. Nothing else changes.</p>
            <div class="row"><button class="primary" data-testid="serial-update" disabled={busy} onclick={() => act(serialInstall)}>Update</button></div>
          {:else if st.installed}
            <p class="ok" data-testid="serial-installed">Arduino IDE connection installed in:</p>
            <code class="block">{st.sketchbook}/hardware/pinboard</code>
            <div class="row"><button disabled={busy} onclick={() => act(serialUninstall)}>Uninstall</button></div>
          {:else}
            <p>One-time step: Pinboard copies a small helper into the folder below, which the Arduino IDE reads at startup to find the virtual port. No admin rights needed, and nothing is written until you click.</p>
            <code class="block">{st.sketchbook}/hardware/pinboard</code>
            <div class="row"><button class="primary" data-testid="serial-install" disabled={busy} onclick={() => act(serialInstall)}>Install Arduino IDE connection</button></div>
          {/if}
          {#if wrote.length}
            <ul class="wrote" data-testid="serial-wrote">{#each wrote as w}<li>{w}</li>{/each}</ul>
          {/if}
        </section>

        <section>
          <h4>Board detection</h4>
          <button
            class="switch"
            role="switch"
            aria-checked={st.identify_as_arduino}
            aria-describedby="identify-note"
            disabled={busy}
            data-testid="serial-identify"
            onclick={() => setIdentify(!st!.identify_as_arduino)}
          >
            <span class="track" class:on={st.identify_as_arduino} aria-hidden="true"><i></i></span>
            <span>Identify as an Arduino Uno/Mega (lets the Arduino IDE auto-select the board)</span>
          </button>
          <p id="identify-note" class="hint" data-testid="serial-identify-note">Uses Arduino's USB identifiers for compatibility only; Pinboard is not affiliated with Arduino.{#if !st.identify_as_arduino}{' '}Off: pick the board yourself in the IDE under Tools &gt; Board.{/if}</p>
          {#if restartNote}<p class="ok" role="status" data-testid="serial-identify-restart">Saved. Restart the Arduino IDE for the change to take effect.</p>{/if}
        </section>
      {/if}
      {#if err}<p class="bad" data-testid="serial-error">{err}</p>{/if}
    </div>
  </div>
{/if}

<style>
  /* Fixed, above the status bar and above the zoom pill (bottom-right of the canvas), never wider than the window. */
  .panel {
    position: fixed;
    right: 16px;
    bottom: calc(var(--statusbar-h) + 64px);
    width: min(420px, calc(100vw - 32px));
    max-height: calc(100vh - var(--topbar-h) - var(--statusbar-h) - 80px);
    display: flex;
    flex-direction: column;
    box-sizing: border-box;
    background: var(--surface);
    color: var(--text);
    border-radius: var(--radius-lg);
    box-shadow: var(--shadow-pop);
    font-size: var(--fs-sm);
    line-height: 1.5;
    z-index: 60;
    white-space: normal;
    overflow-wrap: anywhere;
  }
  .panel:focus {
    outline: none;
  }
  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 12px 12px 4px 16px;
  }
  h3 {
    margin: 0;
    font-size: 14px;
  }
  h4 {
    margin: 0 0 4px;
    font-size: var(--fs-xs);
    font-weight: 600;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--text-2);
  }
  .x {
    display: grid;
    place-items: center;
    width: 24px;
    height: 24px;
    padding: 0;
    border: 0;
    border-radius: var(--radius-sm);
    background: none;
    color: var(--text-2);
    cursor: pointer;
  }
  .x:hover {
    background: var(--field);
    color: var(--text);
  }
  .scroll {
    overflow-y: auto;
    overflow-x: hidden;
    padding: 0 16px 16px;
    min-height: 0;
  }
  section {
    margin-top: 14px;
  }
  section + section {
    padding-top: 12px;
    border-top: 1px solid var(--border);
  }
  p {
    margin: 6px 0;
    color: var(--text-2);
  }
  .lead {
    color: var(--text);
    margin-top: 4px;
  }
  .steps {
    margin: 4px 0 0;
    padding-left: 20px;
    color: var(--text-2);
  }
  .steps li {
    margin: 4px 0;
    padding-left: 2px;
  }
  code {
    padding: 2px 6px;
    background: var(--surface-2);
    border-radius: var(--radius-sm);
    font-family: var(--font-mono);
    font-size: 12px;
    overflow-wrap: anywhere;
    word-break: break-all;
  }
  code.block {
    display: block;
    padding: 6px 8px;
    margin: 6px 0;
    white-space: pre-wrap;
  }
  .row {
    margin-top: 8px;
  }
  button:not(.x) {
    padding: 6px 12px;
    border-radius: var(--radius-md);
    border: 0;
    background: var(--field);
    color: var(--text);
    font: inherit;
    cursor: pointer;
  }
  button.primary {
    background: var(--accent);
    color: var(--accent-text);
  }
  .ok {
    color: var(--success);
  }
  .bad {
    color: var(--danger);
  }
  .status {
    color: var(--text);
    font-weight: 500;
  }
  .hint {
    font-size: 11.5px;
  }
  button.switch {
    display: flex;
    align-items: flex-start;
    gap: 10px;
    width: calc(100% + 8px);
    box-sizing: border-box;
    padding: 6px 8px;
    margin: 0 0 0 -8px;
    text-align: left;
    background: none;
  }
  button.switch:hover:not(:disabled) {
    background: var(--field);
  }
  button.switch:disabled {
    opacity: 0.6;
    cursor: default;
  }
  .track {
    flex: none;
    width: 32px;
    height: 18px;
    margin-top: 1px;
    border-radius: var(--radius-pill);
    background: var(--border-strong);
    position: relative;
  }
  .track i {
    position: absolute;
    top: 2px;
    left: 2px;
    width: 14px;
    height: 14px;
    border-radius: 50%;
    background: var(--surface);
    transition: transform 0.12s;
  }
  .track.on {
    background: var(--accent);
  }
  .track.on i {
    transform: translateX(14px);
  }
  .wrote {
    margin: 8px 0;
    padding-left: 16px;
    color: var(--text-2);
    font-size: 11.5px;
    overflow-wrap: anywhere;
  }
</style>
