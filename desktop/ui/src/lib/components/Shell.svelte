<script lang="ts">
  import type { BoardInfo } from '../api';
  import TopBar from './TopBar.svelte';
  import ComponentsPanel from './ComponentsPanel.svelte';
  import Canvas from './Canvas.svelte';
  import StatusBar from './StatusBar.svelte';

  let { board, onhome }: { board: BoardInfo; onhome: () => void } = $props();
  let mode = $state<'build' | 'program'>('build');
</script>

<div class="shell" data-testid="shell">
  <TopBar {onhome} bind:mode />
  <div class="body">
    <ComponentsPanel />
    <Canvas />
  </div>
  <StatusBar board={board.name} />
</div>

<style>
  .shell {
    display: flex;
    flex-direction: column;
    height: 100%;
    animation: fade-up 0.3s var(--ease);
  }
  .body {
    flex: 1;
    display: flex;
    min-height: 0;
  }
</style>
