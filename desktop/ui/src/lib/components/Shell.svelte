<script lang="ts">
  import { untrack } from 'svelte';
  import { getBoard, inTauri, simApplySchematic, type BoardInfo } from '../api';
  import type { BoardData } from '../board';
  import { CircuitStore } from '../circuit/store.svelte';
  import TopBar from './TopBar.svelte';
  import ComponentsPanel from './ComponentsPanel.svelte';
  import Canvas from './canvas/Canvas.svelte';
  import Toasts from './Toasts.svelte';
  import StatusBar from './StatusBar.svelte';
  import ProgramMode from '../program/ProgramMode.svelte';
  import InstrumentRail from '../instruments/InstrumentRail.svelte';
  import InstrumentFlyout from '../instruments/InstrumentFlyout.svelte';
  import SerialDrawer from '../serial/SerialDrawer.svelte';
  import { serial } from '../program/serialStore.svelte';
  import { hasUnsavedWork } from '../program/unsaved';
  import { session } from '../project/session.svelte';
  import { fromProject } from '../project/fromProject';
  import { sim } from '../sim/sim.svelte';
  import { isMac } from '../keys';
  import SerialPanel from '../serial/SerialPanel.svelte';
  import IdeHint from '../serial/IdeHint.svelte';

  let { board }: { board: BoardInfo } = $props();
  let mode = $state<'build' | 'program'>('build');
  let data = $state<BoardData | null>(null);
  const store = new CircuitStore();
  // Exposed for the screenshot scenarios (lights an LED without a simulation).
  (window as unknown as { __pinboard: CircuitStore }).__pinboard = store;

  sim.start();
  serial.start(); // collect the sketch's USART0 output also while the Build-mode drawer is closed
  let monitorOpen = $state(false);
  {
    // dev/screenshot hooks (browser mode has no simulator)
    const w = window as unknown as { __pbSerial?: (s: string) => void; __pbConnect?: (c: boolean) => void };
    w.__pbSerial = (t) => serial.feedText(t);
    w.__pbConnect = (c) => (serial.connected = c);
  }
  const loadTemplate = (id: string) => sim.loadTemplate(id, board.id, store);
  const loadHex = () => sim.loadHexFile(board.id, store);

  // Push the circuit to the simulation whenever it changes (debounced; no disk write).
  $effect(() => {
    if (!store.ready) return;
    const project = store.project();
    const t = setTimeout(() => {
      store.synced = { n: store.synced.n + 1, project };
      simApplySchematic(project).then(
        () => (store.simError = null),
        (e) => (store.simError = String(e)),
      );
    }, 250);
    return () => clearTimeout(t);
  });

  $effect(() => {
    getBoard(board.id).then((d) => {
      data = d;
      sim.clockHz = d.board.clock_hz ?? 16_000_000;
      void store.init(d.id, d.art.width_mm, d.art.height_mm).then(() => {
        // A project opened from disk: load its circuit; a scratch project starts empty.
        if (session.info) {
          const l = fromProject(session.initial);
          store.bbs = l.bbs;
          store.parts = l.parts;
          store.wires = l.wires;
        }
        session.attach(JSON.stringify(store.project()), () => store.project());
        loaded = true;
      });
    });
  });
  let loaded = $state(false);
  // Cmd/Ctrl+1 Build, Cmd/Ctrl+2 Program (as in the old app).
  function onmodekey(e: KeyboardEvent) {
    if (!(isMac ? e.metaKey : e.ctrlKey) || e.altKey || e.shiftKey || session.dialog) return;
    if (e.key === '1') mode = 'build';
    else if (e.key === '2') mode = 'program';
    else return;
    e.preventDefault();
  }
  // Dirty tracking: compare the circuit against the last saved one.
  $effect(() => {
    if (!loaded) return;
    const json = JSON.stringify(store.project());
    untrack(() => session.edited(json));
  });
  // Program mode works on the project folder, so an unsaved scratch project is saved first.
  $effect(() => {
    if (mode === 'program' && session.scratch && inTauri()) {
      mode = 'build';
      void session.save();
    }
  });
</script>

<!-- Close guard: source edits not yet written to disk (Program mode mounted, or a failed leave-save). -->
<svelte:window onkeydown={onmodekey} onbeforeunload={(e) => { if (session.dirty || hasUnsavedWork()) { e.preventDefault(); e.returnValue = ''; } }} />

<div class="shell" data-testid="shell">
  <TopBar
    onhome={session.backToStart}
    bind:mode
    canUndo={store.canUndo}
    canRedo={store.canRedo}
    onundo={() => store.undo()}
    onredo={() => store.redo()}
    oncheck={() => store.check()}
    ontemplate={loadTemplate}
    onloadhex={loadHex}
    {store}
  />
  {#if mode === 'program'}
    <ProgramMode onleave={() => (mode = 'build')} />
  {:else}
    <div class="body" id="mode-panel" role="tabpanel" aria-labelledby="mode-tab-build">
      <ComponentsPanel {store} ontemplate={loadTemplate} />
      <div class="stage">
        <Canvas {data} {store} />
        <InstrumentFlyout {store} />
        <Toasts {store} />
      </div>
      <!-- Last in DOM order, so Tab order follows the visual order (rail on the far right). -->
      <InstrumentRail />
    </div>
    {#if monitorOpen}<SerialDrawer onclose={() => (monitorOpen = false)} />{/if}
    <StatusBar board={board.name} bind:monitorOpen />
  {/if}
  <SerialPanel />
  <IdeHint program={mode === 'program'} />
</div>

<style>
  .shell {
    display: flex;
    flex-direction: column;
    height: 100%;
  }
  .body {
    flex: 1;
    display: flex;
    min-height: 0;
  }
  .stage {
    flex: 1;
    position: relative;
    display: flex;
    min-width: 0;
  }
</style>
