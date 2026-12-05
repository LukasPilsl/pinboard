<script lang="ts">
  import { tablist } from '../a11y/tablist';
  import { focusTrap } from '../a11y/focusTrap';
  import { onDestroy, onMount } from 'svelte';
  import { Check, ArrowRight, ChevronDown, Plus, Files, Terminal, Cable, ChartSpline, Trash2, ArrowDownToLine, X } from '@lucide/svelte';
  import { projectCurrent, setProgramModeEnabled, inTauri } from '../api';
  import type { ProjectInfo } from '../types';
  import Editor from './Editor.svelte';
  import OutputPane from './OutputPane.svelte';
  import ProblemsPane from './ProblemsPane.svelte';
  import SerialMonitor from './SerialMonitor.svelte';
  import SerialPlotter from './SerialPlotter.svelte';
  import { DIALOG_BODY, DIALOG_TITLE, reduce, viewFor, type EnableAction, type Enabled } from './enableState';
  import { listSources, readSource, writeSource, validNewName } from './files';
  import { browserMock, type Diag } from './programApi';
  import { build } from './buildStore.svelte';
  import { shortcutLabel } from '../keys';
  import { session } from '../project/session.svelte';
  import { serial } from './serialStore.svelte';
  import { hasUnsavedWork, markSaved, restoreBuffer, saveOnLeave } from './unsaved';

  let { onleave }: { onleave: () => void } = $props();

  interface SrcFile { path: string; saved: string; text: string }
  type Tab = 'output' | 'problems' | 'monitor' | 'plotter';

  let enabled = $state<Enabled>(null);
  let project = $state<ProjectInfo | null>(null);
  let dir = ''; // project folder the buffers belong to (keys unsaved.ts)
  let files = $state<SrcFile[]>([]);
  let active = $state('');
  let tab = $state<Tab>('output');
  let drawerH = $state(250);
  let drawerOpen = $state(true);
  let sideOpen = $state(false);
  let reveal = $state<{ line: number; col: number; n: number } | null>(null);
  let cursor = $state({ line: 1, col: 1 });
  let adding = $state(false);
  let newName = $state('');
  let newErr = $state('');
  let failure = $state('');

  const view = $derived(viewFor(enabled));
  const BOARDS: Record<string, string> = { uno: 'Arduino Uno', mega2560: 'Arduino Mega or Mega 2560' };
  const boardName = $derived(BOARDS[project?.controller ?? 'uno'] ?? project?.controller ?? 'Arduino Uno');
  const current = $derived(files.find((f) => f.path === active));
  const dirty = (f: SrcFile) => f.text !== f.saved;

  onMount(() => {
    build.start();
    serial.start();
    const w = window as unknown as { __pbSerial?: (s: string) => void; __pbConnect?: (c: boolean) => void };
    w.__pbSerial = (s) => serial.feedText(s); // dev/screenshot hooks (browser mode has no simulator)
    w.__pbConnect = (c) => (serial.connected = c);
    (async () => {
      project = await projectCurrent();
      dir = project?.dir ?? '';
      enabled = project ? project.program_mode_enabled : (browserMock().program_mode_enabled ?? null);
      const names = await listSources();
      files = await Promise.all(names.map(async (path) => {
        const { text, saved } = restoreBuffer(dir, path, await readSource(path));
        return { path, saved, text };
      }));
      active = (files.find((f) => f.path.endsWith('.ino')) ?? files[0])?.path ?? '';
    })();
  });

  // Leaving Program mode (to Build, or on exit) writes dirty tabs; failed writes are kept for the next visit.
  onDestroy(() => {
    void saveOnLeave(dir, files, writeSource);
  });

  async function act(a: EnableAction) {
    const prev = enabled;
    const r = reduce(enabled, a);
    enabled = r.enabled;
    if (r.persist !== undefined) {
      try {
        project = inTauri() ? await setProgramModeEnabled(r.persist) : project;
        failure = '';
      } catch (e) {
        enabled = prev;
        failure = String(e);
        return;
      }
    }
    if (r.leave) onleave();
  }

  async function saveFile(f: SrcFile | undefined) {
    if (!f || !dirty(f)) return;
    const text = f.text;
    await writeSource(f.path, text);
    f.saved = text;
    markSaved(dir, f.path, text);
  }
  const saveAll = async () => {
    for (const f of files) await saveFile(f);
  };

  function verify() {
    tab = 'output';
    drawerOpen = true;
    build.run(false, saveAll);
  }
  function upload() {
    tab = 'output';
    drawerOpen = true;
    build.run(true, saveAll);
  }

  function goto(d: Diag) {
    const f = files.find((x) => x.path === d.file || x.path.endsWith('/' + d.file));
    if (!f || d.line == null) return;
    active = f.path;
    reveal = { line: d.line, col: d.col ?? 1, n: (reveal?.n ?? 0) + 1 };
  }

  async function addFile() {
    const err = validNewName(newName, files.map((f) => f.path));
    if (err) return (newErr = err);
    const name = newName.trim();
    await writeSource(name, '');
    files = [...files, { path: name, saved: '', text: '' }];
    active = name;
    adding = false;
    newName = '';
    newErr = '';
  }

  function openTab(t: Tab) {
    tab = t;
    drawerOpen = true;
  }

  function dragDrawer(e: PointerEvent) {
    const startY = e.clientY;
    const start = drawerH;
    const move = (m: PointerEvent) => (drawerH = Math.max(120, Math.min(600, start + startY - m.clientY)));
    const up = () => {
      window.removeEventListener('pointermove', move);
      window.removeEventListener('pointerup', up);
    };
    window.addEventListener('pointermove', move);
    window.addEventListener('pointerup', up);
  }

  function onkey(e: KeyboardEvent) {
    if (!(e.metaKey || e.ctrlKey) || e.altKey || e.shiftKey) return;
    const k = e.key.toLowerCase();
    if (k === 's' && view.greyed === false) {
      e.preventDefault();
      saveFile(current);
    } else if ((k === 'r' || k === 'u') && !session.dialog) {
      // Verify / Upload (the old app's Cmd/Ctrl+R and Cmd/Ctrl+U); R must not reload the webview.
      e.preventDefault();
      if (view.greyed || build.running) return;
      if (k === 'r') verify();
      else upload();
    }
  }

  const problemCount = $derived(build.diags.filter((d) => d.severity !== 'note').length);
</script>

<svelte:window onkeydown={onkey} onbeforeunload={(e) => { if (hasUnsavedWork(files)) { e.preventDefault(); e.returnValue = ''; } }} />

<div class="program" id="mode-panel" role="tabpanel" aria-labelledby="mode-tab-program" data-testid="program-mode">
  <div class="toolbar">
    <button class="round" title="Verify ({shortcutLabel('R')})" aria-label="Verify" disabled={view.greyed || build.running} onclick={verify} data-testid="verify"><Check size={18} strokeWidth={2.6} /></button>
    <button class="round" title="Upload ({shortcutLabel('U')})" aria-label="Upload" disabled={view.greyed || build.running} onclick={upload} data-testid="upload"><ArrowRight size={18} strokeWidth={2.6} /></button>
    <label class="board" title="Board of this project">
      <select aria-label="Board" disabled={view.greyed}><option>{boardName}</option></select><ChevronDown size={13} />
    </label>
    <span class="sp"></span>
    {#if view.showSwitch}
      <button class="switch" role="switch" aria-checked={enabled === true} onclick={() => act('toggle')} data-testid="programming-switch" title="Programming on: Pinboard owns the virtual board. Off: the Arduino IDE can connect.">
        <span class="lbl">Programming: <b>{enabled ? 'On' : 'Off'}</b></span>
        <span class="track" class:on={enabled}><i></i></span>
      </button>
    {/if}
    <button class="tool" title="Serial Plotter" aria-label="Serial Plotter" disabled={view.greyed} onclick={() => openTab('plotter')}><ChartSpline size={18} /></button>
    <button class="tool" title="Serial Monitor" aria-label="Serial Monitor" disabled={view.greyed} onclick={() => openTab('monitor')}><Cable size={18} /></button>
  </div>

  <div class="work" class:greyed={view.greyed} inert={view.greyed} data-testid="program-work">
    <nav class="rail" aria-label="Program tools">
      <button class:sel={sideOpen} title="Project files" aria-label="Project files" onclick={() => (sideOpen = !sideOpen)}><Files size={21} strokeWidth={1.6} /></button>
      <button class:sel={drawerOpen && tab === 'output'} title="Output" aria-label="Output" onclick={() => openTab('output')}><Terminal size={21} strokeWidth={1.6} /></button>
      <button class:sel={drawerOpen && tab === 'monitor'} title="Serial Monitor" aria-label="Serial Monitor" onclick={() => openTab('monitor')}><Cable size={21} strokeWidth={1.6} /></button>
      <button class:sel={drawerOpen && tab === 'plotter'} title="Serial Plotter" aria-label="Serial Plotter" onclick={() => openTab('plotter')}><ChartSpline size={21} strokeWidth={1.6} /></button>
    </nav>

    {#if sideOpen}
      <aside class="side" data-testid="file-list">
        <h4>PROJECT FILES</h4>
        {#each files as f}
          <button class="file" class:on={f.path === active} onclick={() => (active = f.path)}>{f.path}{dirty(f) ? ' ●' : ''}</button>
        {/each}
      </aside>
    {/if}

    <div class="main">
      <div class="tabs" role="tablist" aria-label="Open files" use:tablist>
        {#each files as f, i}
          <button role="tab" id="ftab-{i}" class="ftab" class:on={f.path === active} aria-selected={f.path === active} aria-controls="file-panel" tabindex={f.path === active ? 0 : -1} onclick={() => (active = f.path)}>
            {f.path}{#if dirty(f)}<i class="dot" title="Unsaved changes"></i>{/if}
          </button>
        {/each}
        {#if adding}
          <form class="newfile" onsubmit={(e) => { e.preventDefault(); addFile(); }}>
            <!-- svelte-ignore a11y_autofocus -->
            <input bind:value={newName} placeholder="name.cpp" aria-label="New file name" autofocus onkeydown={(e) => e.key === 'Escape' && ((adding = false), (newErr = ''))} />
            {#if newErr}<span class="nerr">{newErr}</span>{/if}
          </form>
        {:else}
          <button class="plus" title="New file" aria-label="New file" onclick={() => (adding = true)} data-testid="new-file"><Plus size={15} /></button>
        {/if}
      </div>
      <div class="editorbox" id="file-panel" role="tabpanel" aria-label="Editor" aria-labelledby="ftab-{Math.max(0, files.findIndex((f) => f.path === active))}">
        {#if current}
          <Editor path={current.path} text={current.text} {reveal}
            onedit={(t) => { current!.text = t; }} onsave={() => saveFile(current)}
            oncursor={(l, c) => (cursor = { line: l, col: c })} />
        {/if}
      </div>

      {#if drawerOpen}
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <div class="grip" onpointerdown={dragDrawer}></div>
        <section class="drawer" style:height="{drawerH}px">
          <div class="dtabs" role="tablist" aria-label="Output panels" use:tablist>
            <button role="tab" id="dtab-output" aria-selected={tab === 'output'} aria-controls="drawer-panel" tabindex={tab === 'output' ? 0 : -1} class:on={tab === 'output'} onclick={() => (tab = 'output')}>Output</button>
            <button role="tab" id="dtab-problems" aria-selected={tab === 'problems'} aria-controls="drawer-panel" tabindex={tab === 'problems' ? 0 : -1} class:on={tab === 'problems'} onclick={() => (tab = 'problems')}>Problems{#if problemCount}<span class="badge">{problemCount}</span>{/if}</button>
            <button role="tab" id="dtab-monitor" aria-selected={tab === 'monitor'} aria-controls="drawer-panel" tabindex={tab === 'monitor' ? 0 : -1} class:on={tab === 'monitor'} onclick={() => (tab = 'monitor')}>Serial Monitor</button>
            <button role="tab" id="dtab-plotter" aria-selected={tab === 'plotter'} aria-controls="drawer-panel" tabindex={tab === 'plotter' ? 0 : -1} class:on={tab === 'plotter'} onclick={() => (tab = 'plotter')}>Serial Plotter</button>
            <span class="sp"></span>
            {#if tab === 'monitor'}
              <button class="ico" class:sel={serial.autoscroll} title="Autoscroll" aria-label="Autoscroll" aria-pressed={serial.autoscroll} onclick={() => (serial.autoscroll = !serial.autoscroll)}><ArrowDownToLine size={15} /></button>
            {/if}
            {#if tab === 'monitor' || tab === 'plotter'}
              <button class="ico" title="Clear" aria-label="Clear" onclick={() => serial.clear()}><Trash2 size={15} /></button>
            {:else}
              <button class="ico" title="Clear output" aria-label="Clear output" onclick={() => build.clear()}><Trash2 size={15} /></button>
            {/if}
            <button class="ico" title="Close drawer" aria-label="Close drawer" onclick={() => (drawerOpen = false)}><X size={15} /></button>
          </div>
          <div class="dbody" id="drawer-panel" role="tabpanel" aria-labelledby="dtab-{tab}">
            {#if tab === 'output'}<OutputPane onrecheck={() => build.recheck(saveAll)} />
            {:else if tab === 'problems'}<ProblemsPane ongoto={goto} />
            {:else if tab === 'monitor'}<SerialMonitor />
            {:else}<SerialPlotter />{/if}
          </div>
        </section>
      {/if}
    </div>
  </div>

  <footer class="status">
    {#if failure}<span class="fail">{failure}</span>{/if}
    <span class="sp"></span>
    <span>Ln {cursor.line}, Col {cursor.col}</span>
    <span>{boardName} [{serial.connected ? 'virtual board' : 'not connected'}]</span>
  </footer>

  {#if view.dialog}
    <div class="scrim">
      <div class="dialog" role="dialog" aria-modal="true" aria-labelledby="pm-title" data-testid="enable-dialog" use:focusTrap>
        <h2 id="pm-title">{DIALOG_TITLE}</h2>
        <p>{DIALOG_BODY}</p>
        <div class="btns">
          <button class="ghost" onclick={() => act('keep-disabled')} data-testid="keep-disabled">Keep disabled</button>
          <button class="primary" onclick={() => act('enable')} data-testid="enable">Enable</button>
        </div>
      </div>
    </div>
  {:else if view.showEnableBanner}
    <div class="banner" data-testid="enable-banner">
      <div>
        <strong>Programming is off for this project.</strong>
        <span>The virtual COM port is available to the Arduino IDE. Enable programming to edit and upload here.</span>
      </div>
      <button class="primary" onclick={() => act('enable')} data-testid="enable-banner-button">Enable</button>
    </div>
  {/if}
</div>

<style>
  .program {
    --mono: 'JetBrains Mono', 'SF Mono', Menlo, Consolas, 'DejaVu Sans Mono', monospace;
    --p-font: var(--font);
    --p-bg: var(--surface); --p-rail: var(--bg); --p-console: var(--surface); --p-tabs: var(--surface-2); --p-toolbar: var(--surface);
    --p-text: var(--text); --p-text-dim: var(--text-2); --p-border: var(--border); --p-hover: var(--surface-hover); --p-input: var(--surface);
    --p-chip: var(--surface-2); --p-err: var(--danger); --p-warn: var(--warn); --p-bar: var(--surface-2); --p-grid: var(--border);
    --p-teal: var(--accent); --p-btn: var(--accent);
    position: relative;
    flex: 1;
    display: flex;
    flex-direction: column;
    min-height: 0;
    background: var(--p-bg);
    color: var(--p-text);
    font-family: var(--p-font);
    font-size: 13px;
  }
  button { color: inherit; }
  .sp { flex: 1; }

  .toolbar {
    display: flex; align-items: center; gap: 10px; height: var(--topbar-h); padding: 0 var(--sp-3);
    background: var(--p-toolbar); border-bottom: 1px solid var(--p-border);
  }
  .round {
    width: var(--ctl-h); height: var(--ctl-h); border-radius: var(--radius-md); display: grid; place-items: center;
    background: var(--p-btn); color: var(--accent-text);
  }
  .round:hover:not(:disabled) { background: var(--accent-hover); }
  .round:disabled, .tool:disabled { opacity: 0.4; cursor: default; }
  .board { position: relative; display: flex; align-items: center; color: var(--p-text); }
  .board :global(svg) { position: absolute; right: 8px; pointer-events: none; }
  .board select {
    appearance: none; height: var(--ctl-h); min-width: 230px; padding: 0 28px 0 10px; font: 13px var(--p-font);
    color: var(--p-text); background: var(--field); border: 0; border-radius: var(--radius-md);
  }
  .board select:hover { background: var(--field-hover); }
  .tool { width: var(--ctl-h); height: var(--ctl-h); display: grid; place-items: center; color: var(--p-text); border-radius: var(--radius-md); }
  .tool:hover:not(:disabled) { background: var(--p-hover); }
  .switch { display: flex; align-items: center; gap: 8px; padding: 4px 10px; border-radius: var(--radius-md); }
  .switch:hover { background: var(--p-hover); }
  .lbl b { font-weight: 650; }
  .track { width: 32px; height: 18px; border-radius: var(--radius-pill); background: var(--border-strong); position: relative; }
  .track i { position: absolute; top: 2px; left: 2px; width: 14px; height: 14px; border-radius: 50%; background: var(--surface); }
  .track.on { background: var(--p-btn); }
  .track.on i { transform: translateX(14px); }

  .work { flex: 1; display: flex; min-height: 0;  }
  .work.greyed { opacity: 0.38; filter: grayscale(1); }
  .rail { width: 48px; display: flex; flex-direction: column; align-items: center; gap: 4px; padding-top: 8px; background: var(--p-rail); border-right: 1px solid var(--p-border); }
  .rail button { width: 40px; height: 40px; display: grid; place-items: center; color: var(--p-text-dim); border-left: 2px solid transparent; }
  .rail button:hover { color: var(--p-text); }
  .rail button.sel { color: var(--p-text); border-left-color: var(--p-teal); }
  .side { width: 200px; background: var(--p-rail); border-right: 1px solid var(--p-border); padding: 12px 0; }
  .side h4 { margin: 0 14px 8px; font-size: 11px; font-weight: 600; color: var(--p-text-dim); letter-spacing: 0.04em; }
  .file { display: block; width: calc(100% - 16px); margin: 0 8px; text-align: left; padding: 5px 8px; font-size: 12.5px; border-radius: var(--radius-sm); }
  .file:hover { background: var(--p-hover); }
  .file.on { background: var(--p-hover); color: var(--p-teal); }

  .main { flex: 1; min-width: 0; display: flex; flex-direction: column; }
  .tabs { display: flex; align-items: stretch; height: 34px; background: var(--p-tabs); overflow-x: auto; }
  .ftab { position: relative; padding: 0 14px; font-size: 12.5px; color: var(--p-text-dim); display: flex; align-items: center; gap: 8px; white-space: nowrap; transition: color var(--dur) var(--ease); }
  .ftab::after { content: ''; position: absolute; left: 14px; right: 14px; bottom: 0; height: 2px; background: var(--p-teal); transform: scaleX(0); transition: transform var(--dur) var(--ease); }
  .ftab.on { background: var(--p-bg); color: var(--p-text); }
  .ftab.on::after { transform: scaleX(1); }
  .ftab:hover:not(.on) { color: var(--p-text); }
  .dot { width: 8px; height: 8px; border-radius: 50%; background: var(--p-text); display: inline-block; }
  .plus { width: 34px; display: grid; place-items: center; color: var(--p-text-dim); }
  .plus:hover { color: var(--p-text); background: var(--p-hover); }
  .newfile { display: flex; align-items: center; gap: 8px; padding: 0 8px; }
  .newfile input { height: 22px; width: 130px; padding: 0 6px; font: 12.5px var(--p-font); background: var(--field); color: var(--p-text); border: 0; border-radius: var(--radius-sm); }
  .nerr { color: var(--p-err); font-size: 11.5px; white-space: nowrap; }
  .editorbox { flex: 1; min-height: 0; background: var(--p-bg); }

  .grip { height: 4px; cursor: ns-resize; background: var(--p-border); }
  .grip:hover { background: var(--p-teal); }
  .drawer { display: flex; flex-direction: column; background: var(--p-console); min-height: 0; }
  .dtabs { display: flex; align-items: center; height: 36px; padding: 0 var(--sp-3); background: var(--p-tabs); border-bottom: 1px solid var(--p-border); }
  .dtabs [role='tab'] { position: relative; padding: 0 12px; height: 100%; font-size: 12.5px; color: var(--p-text-dim); display: flex; align-items: center; gap: 6px; transition: color var(--dur) var(--ease); }
  .dtabs [role='tab']::after { content: ''; position: absolute; left: 12px; right: 12px; bottom: 0; height: 2px; background: var(--p-teal); transform: scaleX(0); transition: transform var(--dur) var(--ease); }
  .dtabs [role='tab']:hover { color: var(--p-text); }
  .dtabs [role='tab'].on { color: var(--p-text); }
  .dtabs [role='tab'].on::after { transform: scaleX(1); }
  .badge { background: var(--p-err); color: var(--accent-text); font-size: 10.5px; border-radius: var(--radius-sm); padding: 0 6px; }
  .ico { width: 28px; height: 28px; display: grid; place-items: center; color: var(--p-text-dim); border-radius: var(--radius-sm); }
  .ico:hover { background: var(--p-hover); color: var(--p-text); }
  .ico.sel { color: var(--p-teal); }
  .dbody { flex: 1; min-height: 0; }

  .status { display: flex; gap: 20px; align-items: center; height: 24px; padding: 0 14px; background: var(--p-rail); border-top: 1px solid var(--p-border); font-size: 12px; color: var(--p-text-dim); }
  .fail { color: var(--p-err); }

  .scrim { position: absolute; inset: 0; background: rgba(16, 20, 26, 0.45); display: grid; place-items: center; z-index: 5; }
  .dialog { width: min(480px, calc(100% - 40px)); padding: var(--sp-5); background: var(--surface); color: var(--text); border-radius: var(--radius-lg); box-shadow: var(--shadow-pop); }
  .dialog h2 { margin: 0 0 10px; font-size: 17px; }
  .dialog p { margin: 0 0 20px; line-height: 1.55; color: var(--text-2); font-size: 13.5px; }
  .btns { display: flex; justify-content: flex-end; gap: 10px; }
  .primary, .ghost { height: var(--ctl-h); padding: 0 var(--sp-3); border-radius: var(--radius-md); font-weight: 600; }
  .primary { background: var(--p-btn); color: var(--accent-text); }
  .primary:hover { background: var(--accent-hover); }
  .ghost { background: var(--field); color: var(--text); }
  .ghost:hover { background: var(--field-hover); }
  .banner {
    position: absolute; top: 68px; left: 50%; transform: translateX(-50%); z-index: 4; display: flex; align-items: center; gap: 20px;
    padding: var(--sp-3) var(--sp-4); max-width: 560px; background: var(--surface); color: var(--text);
    border-radius: var(--radius-lg); box-shadow: var(--shadow-pop);
  }
  .banner strong { display: block; margin-bottom: 3px; }
  .banner span { color: var(--text-2); font-size: 12.5px; line-height: 1.45; }
</style>
