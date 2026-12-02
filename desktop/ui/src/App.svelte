<script lang="ts">
  import { onMount } from 'svelte';
  import { applyTheme } from './lib/theme.svelte';
  import StartScreen from './lib/components/StartScreen.svelte';
  import Shell from './lib/components/Shell.svelte';
  import {
    dialogPickProject,
    inTauri,
    onProjectOpened,
    onProjectOpenFailed,
    projectCurrent,
    takeStartupError,
  } from './lib/api';
  import { registerCloseGuard } from './lib/project/closeGuard';
  import { hasUnsavedWork } from './lib/program/unsaved';
  import { session } from './lib/project/session.svelte';
  import ProjectDialogs from './lib/project/ProjectDialogs.svelte';

  let openError = $state<string | null>(null);
  applyTheme();

  const mac = typeof navigator !== 'undefined' && /Mac/.test(navigator.platform);
  function onkeydown(e: KeyboardEvent) {
    if (!(mac ? e.metaKey : e.ctrlKey) || e.altKey || e.shiftKey || session.dialog) return;
    const k = e.key.toLowerCase();
    if (k === 'n') session.newProject();
    else if (k === 'o') session.openDialog(dialogPickProject);
    else if (k === 's') void session.save();
    else return;
    e.preventDefault();
  }

  // Window title: "<Name> — Pinboard", with a dot while there are unsaved changes.
  $effect(() => {
    const t = session.title;
    document.title = t;
    if (inTauri()) import('@tauri-apps/api/window').then((w) => w.getCurrentWindow().setTitle(t)).catch(() => {});
  });

  onMount(() => {
    // Listeners first, then the cold-start recovery: an event emitted before the listener
    // registered is picked up by project_current / take_startup_error instead.
    const unlisten = [
      onProjectOpened((p) => {
        openError = null;
        if (session.info?.path !== p.path) session.openRecent(p.path);
      }),
      onProjectOpenFailed((e) => (openError = e)),
    ];
    projectCurrent().then((p) => {
      if (p && !session.board) void session.openProject(p.path);
    });
    takeStartupError().then((e) => {
      if (e) openError = e;
    });
    if (inTauri()) {
      import('@tauri-apps/api/window').then((w) => {
        unlisten.push(registerCloseGuard(w.getCurrentWindow(), session, hasUnsavedWork));
      });
    }
    return () => {
      unlisten.forEach((u) => u.then((f) => f()));
    };
  });
</script>

<svelte:window {onkeydown} />

{#if session.board}
  {#key session.key}
    <Shell board={session.board} />
  {/key}
{:else}
  <StartScreen onpick={(b) => session.startScratch(b)} />
{/if}
{#if openError || session.error}
  <p class="open-error" role="alert" data-testid="open-error">{openError ?? session.error}</p>
{/if}
<ProjectDialogs />

<style>
  .open-error {
    position: fixed;
    top: 14px;
    left: 50%;
    transform: translateX(-50%);
    margin: 0;
    padding: 8px 14px;
    border-radius: var(--radius-md);
    background: var(--surface);
    color: var(--danger);
    border: 1px solid currentColor;
    font-size: 13px;
    z-index: 10;
  }
</style>
