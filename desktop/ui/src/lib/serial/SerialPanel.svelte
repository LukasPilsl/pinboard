<script lang="ts">
  import { onMount } from 'svelte';
  import { serialStatus, serialInstall, serialUninstall, chipLabel, type SerialStatus } from './serialApi';
  import { session } from '../project/session.svelte';
  import { setProgramModeEnabled } from '../api';

  let st = $state<SerialStatus | null>(null);
  let open = $state(false);
  let busy = $state(false);
  let err = $state<string | null>(null);
  let wrote = $state<string[]>([]);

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
          {#if st.state === 'blocked'}
            <p class="warn" data-testid="serial-blocked">Program mode is on: port not exposed. Pinboard compiles and uploads for this project itself.</p>
            <button data-testid="serial-leave-program" onclick={leaveProgramMode}>Turn Program mode off</button>
          {/if}
          {#if st.state === 'exposed' && st.port}
            <p>Port to select in the IDE (Tools &gt; Port):</p>
            <code data-testid="serial-port">{st.port}</code>
          {/if}
          {#if st.installed}
            <p class="ok">IDE helper installed in {st.sketchbook}.</p>
            <button disabled={busy} onclick={() => act(serialUninstall)}>Uninstall helper</button>
          {:else}
            <p>One-time step: Pinboard copies a small helper (<code>hardware/pinboard</code>) into your Arduino sketchbook <code>{st.sketchbook}</code> so the IDE can list the port. No admin rights. Nothing is written until you click.</p>
            <button class="primary" data-testid="serial-install" disabled={busy} onclick={() => act(serialInstall)}>Install helper</button>
          {/if}
          {#if wrote.length}
            <ul class="wrote" data-testid="serial-wrote">{#each wrote as w}<li>{w}</li>{/each}</ul>
            <p class="hint">Restart the Arduino IDE once so it finds the helper.</p>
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
  .chip i { width: 7px; height: 7px; border-radius: 50%; background: var(--text-3); }
  .chip i.on { background: var(--success); }
  .chip i.off { background: var(--warn); }
  .panel { position: absolute; right: 0; bottom: 26px; width: 360px; padding: 14px 16px; background: var(--surface); color: var(--text); border: 1px solid var(--border); border-radius: 10px; box-shadow: var(--shadow-lg); font-size: 12.5px; line-height: 1.45; z-index: 20; }
  h3 { margin: 0 0 6px; font-size: 14px; }
  p { margin: 8px 0; color: var(--text-2); }
  .lead { color: var(--text); }
  code { display: inline-block; padding: 2px 6px; background: var(--surface-2); border-radius: 5px; font-size: 12px; overflow-wrap: anywhere; }
  button:not(.chip) { padding: 5px 12px; border-radius: 6px; border: 1px solid var(--border); background: var(--surface-2); color: var(--text); font: inherit; cursor: pointer; }
  button.primary { background: var(--accent); color: var(--accent-text); border-color: var(--accent); }
  .warn { color: var(--warn); }
  .ok { color: var(--success); }
  .bad { color: var(--danger); }
  .hint { font-size: 11.5px; }
  .wrote { margin: 8px 0; padding-left: 16px; color: var(--text-2); font-size: 11.5px; overflow-wrap: anywhere; }
</style>
