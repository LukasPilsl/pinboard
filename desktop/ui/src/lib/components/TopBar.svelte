<script lang="ts">
  import { Maximize, Undo2, Redo2, CircleCheck, Play, Square, RotateCcw } from '@lucide/svelte';
  import AppMenu from './AppMenu.svelte';
  import IconButton from './IconButton.svelte';
  import SpeedSlider from './SpeedSlider.svelte';
  import ThemeToggle from './ThemeToggle.svelte';
  import ModeSwitch from './ModeSwitch.svelte';

  interface Props {
    onhome: () => void;
    mode?: 'build' | 'program';
    canUndo?: boolean;
    canRedo?: boolean;
    onundo?: () => void;
    onredo?: () => void;
    oncheck?: () => void;
  }
  let { onhome, mode = $bindable('build'), canUndo = false, canRedo = false, onundo, onredo, oncheck }: Props = $props();
  let speed = $state(1);
</script>

<header class="bar">
  <div class="left">
    <AppMenu {onhome} />
    <ModeSwitch bind:mode />
  </div>
  <div class="group centre">
    <IconButton icon={Maximize} label="Fit to view" text="Fit" onclick={() => window.dispatchEvent(new Event('pinboard:fit'))} />
    <span class="div"></span>
    <IconButton icon={Undo2} label="Undo" disabled={!canUndo} onclick={onundo} />
    <IconButton icon={Redo2} label="Redo" disabled={!canRedo} onclick={onredo} />
    <span class="div"></span>
    <IconButton icon={CircleCheck} label="Check circuit" text="Check" onclick={oncheck} />
  </div>
  <div class="right">
    <div class="group">
      <IconButton icon={Play} label="Run" text="Run" variant="primary" />
      <IconButton icon={Square} label="Stop" />
      <IconButton icon={RotateCcw} label="Reset" />
    </div>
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
    padding: 0 14px;
    background: var(--surface);
    border-bottom: 1px solid var(--border);
    box-shadow: var(--shadow-sm);
    position: relative;
    z-index: 10;
  }
  .left {
    display: flex;
    align-items: center;
    gap: 12px;
  }
  .right {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 18px;
  }
  .group {
    display: flex;
    align-items: center;
    gap: 2px;
    padding: 3px;
    background: var(--surface-2);
    border-radius: var(--radius-md);
  }
  .div {
    width: 1px;
    height: 18px;
    margin: 0 4px;
    background: var(--border);
  }
</style>
