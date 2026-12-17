<script lang="ts">
  import { Maximize, Undo2, Redo2, CircleCheck, Play, Pause, Square } from '@lucide/svelte';
  import AppMenu from './AppMenu.svelte';
  import IconButton from './IconButton.svelte';
  import SpeedSlider from './SpeedSlider.svelte';
  import ThemeToggle from './ThemeToggle.svelte';
  import IdeButton from '../serial/IdeButton.svelte';
  import ModeSwitch from './ModeSwitch.svelte';
  import UpdatePill from '../update/UpdatePill.svelte';
  import { shortcutLabel } from '../keys';
  import { sim } from '../sim/sim.svelte';
  import type { CircuitStore } from '../circuit/store.svelte';

  interface Props {
    onhome: () => void;
    mode?: 'build' | 'program';
    canUndo?: boolean;
    canRedo?: boolean;
    onundo?: () => void;
    onredo?: () => void;
    oncheck?: () => void;
    ontemplate?: (id: string) => void;
    onloadhex?: () => void;
    store: CircuitStore;
  }
  let { onhome, mode = $bindable('build'), canUndo = false, canRedo = false, onundo, onredo, oncheck, ontemplate, onloadhex, store }: Props = $props();
  let speed = $state(1);
  $effect(() => sim.setSpeed(speed, store));
  function onkey(e: KeyboardEvent) {
    if (e.key !== ' ' || e.repeat || e.ctrlKey || e.metaKey || e.altKey || e.defaultPrevented || !sim.loaded) return;
    const t = e.target as HTMLElement | null;
    if (t?.closest('input, textarea, select, button, [contenteditable="true"], .monaco-editor, [role="dialog"]')) return;
    e.preventDefault();
    void (sim.running ? sim.pause() : sim.run());
  }
</script>

<svelte:window onkeydown={onkey} />

<header class="bar">
  <div class="left">
    <AppMenu {onhome} {ontemplate} {onloadhex} />
    <ModeSwitch bind:mode />
  </div>
  <div class="group centre">
    <IconButton icon={Maximize} label="Fit to view" text="Fit" onclick={() => window.dispatchEvent(new Event('pinboard:fit'))} />
    <span class="div"></span>
    <IconButton icon={Undo2} label="Undo" hint="Undo ({shortcutLabel('Z')})" disabled={!canUndo} onclick={onundo} />
    <IconButton icon={Redo2} label="Redo" hint="Redo ({shortcutLabel('Z', { shift: true })})" disabled={!canRedo} onclick={onredo} />
    <span class="div"></span>
    <IconButton icon={CircleCheck} label="Check circuit" text="Check" onclick={oncheck} />
  </div>
  <div class="right">
    <div class="group">
      {#if sim.running}
        <IconButton icon={Pause} label="Pause" hint="Pause (Space): freeze the simulation, keeping its state" text="Pause" variant="run" onclick={sim.pause} />
      {:else}
        <IconButton
          icon={Play}
          label="Run"
          hint={sim.loaded ? (sim.paused ? 'Resume (Space)' : 'Run the simulation (Space)') : 'Load a template or hex file first (menu: Templates, Load hex)'}
          text="Run"
          variant="run"
          disabled={!sim.loaded}
          onclick={sim.run}
        />
      {/if}
      <IconButton icon={Square} label="Stop" hint="Stop: reset to the start" disabled={!sim.loaded || (!sim.running && !sim.paused)} onclick={sim.stop} />
    </div>
    <IdeButton />
    <UpdatePill />
    <SpeedSlider bind:speed />
    <ThemeToggle />
  </div>
</header>

<style>
  .bar {
    display: grid;
    grid-template-columns: 1fr auto 1fr;
    align-items: center;
    height: var(--topbar-h);
    padding: 0 var(--sp-3);
    background: var(--surface);
    border-bottom: 1px solid var(--border);
    position: relative;
    z-index: 10;
  }
  .left {
    display: flex;
    align-items: center;
    align-self: stretch;
    gap: var(--sp-3);
  }
  .right {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: var(--sp-3);
  }
  .group {
    display: flex;
    align-items: center;
    gap: var(--sp-1);
  }
  .div {
    width: 1px;
    height: 16px;
    margin: 0 var(--sp-1);
    background: var(--border);
  }
</style>
