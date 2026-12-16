<script lang="ts">
  import { onMount } from 'svelte';
  import { serialStatus, serialInstall, serialUninstall, serialSetIdentify, chipLabel, type SerialStatus } from './serialApi';
  import { session } from '../project/session.svelte';
  import { setProgramModeEnabled } from '../api';

  let st = $state<SerialStatus | null>(null);
  let open = $state(false);
  let busy = $state(false);
  let err = $state<string | null>(null);
  let wrote = $state<string[]>([]);
  let restartNote = $state(false);

  async function setIdentify(on: boolean) {
    await act(() => serialSetIdentify(on));
    if (!err) restartNote = true;
  }

  async function refresh() {
    try {
      st = await serialStatus();
    } catch (e) {
      err = String(e);
    }
  }
  onMount(() => {
    refresh();
    const t = setInterval(refresh, 2000);
    return () => clearInterval(t);
  });
  // Re-read right after the project or its Program mode flag changes.
  $effect(() => {
    void session.info?.program_mode_enabled;
    void session.info?.path;
    refresh();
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
    await refresh();
  }
  async function leaveProgramMode() {
    try {
      session.info = await setProgramModeEnabled(false);
    } catch (e) {
      err = String(e);
    }
    await refresh();
  }
</script>

{#if st}
  <div class="wrap">
    <button class="chip" data-testid="serial-chip" data-state={st.state} onclick={() => (open = !open)}>
      <i class:on={st.state === 'exposed' && st.installed} class:off={st.state === 'blocked'}></i>{chipLabel(st)}
    </button>
    {#if open}
      <div class="panel" data-testid="serial-panel" role="dialog" aria-label="Arduino IDE connection">
        <h3>Arduino IDE connection</h3>
        <p class="lead">Build and test here, then connect the Arduino IDE to the simulated board: it shows up as a normal port and Upload programs it.</p>
        {#if st.state === 'unsupported'}
          <p>Windows needs a com0com virtual port pair. Install com0com, then pick one port of the pair in the IDE. See docs/serial-ports.md.</p>
        {:else}
          <p class="status" data-testid="serial-message" data-state={st.state}>{st.message}</p>
          {#if st.state === 'blocked'}
            <button data-testid="serial-leave-program" onclick={leaveProgramMode}>Turn Program mode off</button>
          {/if}
          {#if st.state === 'exposed' && st.port}
            <p>Virtual port (listed in the IDE under <b>Pinboard virtual serial port</b>; board {st.board === 'mega2560' ? 'Arduino Mega or Mega 2560' : 'Arduino Uno'}{st.identify_as_arduino ? '' : ', pick it under Tools > Board'}):</p>
            <code data-testid="serial-port">{st.port}</code>
            {#if st.project === 'scratch'}<p class="hint">This is an unsaved project. The port is live now and uploads run in the simulator; save the project when you want to keep it.</p>{/if}
          {/if}
          {#if st.state === 'needs_update'}
            <p>Pinboard adds its Serial Monitor helper to the connection you installed earlier. Nothing else changes.</p>
            <button class="primary" data-testid="serial-update" disabled={busy} onclick={() => act(serialInstall)}>Update</button>
          {:else if st.installed}
            <p class="ok" data-testid="serial-installed">Arduino IDE connection installed in {st.sketchbook}/hardware/pinboard.</p>
            <p data-testid="serial-next">The IDE lists <b>{st.port ?? '/dev/ttysNNN'}</b>{#if st.identify_as_arduino}{' '}as Arduino {st.board === 'mega2560' ? 'Mega 2560' : 'Uno'}{:else}; pick Arduino {st.board === 'mega2560' ? 'Mega or Mega 2560' : 'Uno'} under Tools &gt; Board once{/if}. The port is only there while a project is open and Program mode is off.</p>
            <button disabled={busy} onclick={() => act(serialUninstall)}>Uninstall</button>
          {:else}
            <p>One-time step: Pinboard copies a small helper into <code>{st.sketchbook}/hardware/pinboard</code>, which the Arduino IDE reads at startup to find the virtual port. No admin rights needed, and nothing is written until you click.</p>
            <button class="primary" data-testid="serial-install" disabled={busy} onclick={() => act(serialInstall)}>Install Arduino IDE connection</button>
          {/if}
          <div class="identify">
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
          </div>
          {#if wrote.length}
            <ul class="wrote" data-testid="serial-wrote">{#each wrote as w}<li>{w}</li>{/each}</ul>
          {/if}
        {/if}
        {#if err}<p class="bad" data-testid="serial-error">{err}</p>{/if}
      </div>
    {/if}
  </div>
{/if}

<style>
  .wrap { position: relative; }
  .chip { display: flex; align-items: center; gap: 6px; background: none; border: 0; color: inherit; font: inherit; cursor: pointer; padding: 0; }
  .chip i { width: 8px; height: 8px; border-radius: 50%; background: var(--text-3); }
  .chip i.on { background: var(--success); }
  .chip i.off { background: var(--warn); }
  .panel { position: absolute; right: 0; bottom: 22px; width: 360px; max-width: calc(100vw - 16px); padding: 14px 16px; background: var(--surface); color: var(--text); border-radius: var(--radius-lg); box-shadow: var(--shadow-pop); font-size: var(--fs-sm); line-height: 1.45; z-index: 20; white-space: normal; }
  h3 { margin: 0 0 6px; font-size: 14px; }
  p { margin: 8px 0; color: var(--text-2); }
  .lead { color: var(--text); }
  code { display: inline-block; padding: 2px 6px; background: var(--surface-2); border-radius: var(--radius-sm); font-size: 12px; overflow-wrap: anywhere; }
  button:not(.chip) { padding: 6px 12px; border-radius: var(--radius-md); border: 0; background: var(--field); color: var(--text); font: inherit; cursor: pointer; }
  button.primary { background: var(--accent); color: var(--accent-text); }
  .warn { color: var(--warn); }
  .ok { color: var(--success); }
  .bad { color: var(--danger); }
  .status { color: var(--text); font-weight: 500; }
  .hint { font-size: 11.5px; }
  .identify { margin-top: 12px; padding-top: 10px; border-top: 1px solid var(--border); }
  button.switch { display: flex; align-items: flex-start; gap: 10px; width: calc(100% + 16px); padding: 6px 8px; margin: 0 -8px; text-align: left; background: none; }
  button.switch:hover:not(:disabled) { background: var(--field); }
  button.switch:disabled { opacity: 0.6; cursor: default; }
  .track { flex: none; width: 32px; height: 18px; margin-top: 1px; border-radius: var(--radius-pill); background: var(--border-strong); position: relative; }
  .track i { position: absolute; top: 2px; left: 2px; width: 14px; height: 14px; border-radius: 50%; background: var(--surface); transition: transform 0.12s; }
  .track.on { background: var(--accent); }
  .track.on i { transform: translateX(14px); }
  .wrote { margin: 8px 0; padding-left: 16px; color: var(--text-2); font-size: 11.5px; overflow-wrap: anywhere; }
</style>
