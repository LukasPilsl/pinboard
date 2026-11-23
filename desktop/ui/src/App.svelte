<script lang="ts">
  import { onMount } from 'svelte';
  import { applyTheme } from './lib/theme.svelte';
  import StartScreen from './lib/components/StartScreen.svelte';
  import Shell from './lib/components/Shell.svelte';
  import {
    onProjectOpened,
    onProjectOpenFailed,
    projectCurrent,
    takeStartupError,
    type BoardInfo,
  } from './lib/api';
  import type { ProjectInfo } from './lib/types';

  let board = $state<BoardInfo | null>(null);
  let project = $state<ProjectInfo | null>(null);
  let openError = $state<string | null>(null);
  applyTheme();

  onMount(() => {
    // Listeners first, then the cold-start recovery: an event emitted before the listener
    // registered is picked up by project_current / take_startup_error instead.
    const unlisten = [
      onProjectOpened((p) => {
        project = p;
        openError = null;
      }),
      onProjectOpenFailed((e) => (openError = e)),
    ];
    projectCurrent().then((p) => {
      if (p) project = p;
    });
    takeStartupError().then((e) => {
      if (e) openError = e;
    });
    return () => {
      unlisten.forEach((u) => u.then((f) => f()));
    };
  });
</script>

{#if board}
  <Shell {board} onhome={() => (board = null)} />
{:else}
  {#if openError}
    <p class="open-error" role="alert">Could not open project: {openError}</p>
  {/if}
  <StartScreen onpick={(b) => (board = b)} />
{/if}

<style>
  .open-error {
    position: fixed;
    top: 14px;
    left: 50%;
    transform: translateX(-50%);
    margin: 0;
    padding: 8px 14px;
    border-radius: 8px;
    background: var(--bg);
    color: var(--danger, #c0392b);
    border: 1px solid currentColor;
    font-size: 13px;
    z-index: 10;
  }
</style>
