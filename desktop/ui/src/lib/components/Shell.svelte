<script lang="ts">
  import { getBoard, type BoardInfo } from '../api';
  import type { BoardData } from '../board';
  import TopBar from './TopBar.svelte';
  import ComponentsPanel from './ComponentsPanel.svelte';
  import Canvas from './canvas/Canvas.svelte';
  import StatusBar from './StatusBar.svelte';

  let { board, onhome }: { board: BoardInfo; onhome: () => void } = $props();
  let mode = $state<'build' | 'program'>('build');
  let data = $state<BoardData | null>(null);
  $effect(() => {
    getBoard(board.id).then((d) => (data = d));
  });
</script>

<div class="shell" data-testid="shell">
  <TopBar {onhome} bind:mode />
  <div class="body">
    <ComponentsPanel />
    <Canvas {data} />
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
