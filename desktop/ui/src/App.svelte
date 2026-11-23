<script lang="ts">
  import { applyTheme } from './lib/theme.svelte';
  import StartScreen from './lib/components/StartScreen.svelte';
  import Shell from './lib/components/Shell.svelte';
  import type { BoardInfo } from './lib/api';

  let board = $state<BoardInfo | null>(null);
  applyTheme();
</script>

{#if board}
  <Shell {board} onhome={() => (board = null)} />
{:else}
  <StartScreen onpick={(b) => (board = b)} />
{/if}
