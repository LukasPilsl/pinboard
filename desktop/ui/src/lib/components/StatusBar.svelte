<script lang="ts">
  let { board, running = false }: { board: string; running?: boolean } = $props();
</script>

<footer class="status">
  <span class="state"><i class:on={running}></i>{running ? 'Running' : 'Stopped'}</span>
  <span>{board}</span>
  <span class="sp"></span>
  <span>16 MHz</span>
  <span>Ready</span>
</footer>

<style>
  .status {
    display: flex;
    align-items: center;
    gap: 18px;
    height: var(--statusbar-h);
    padding: 0 14px;
    background: var(--surface);
    border-top: 1px solid var(--border);
    color: var(--text-3);
    font-size: 11.5px;
  }
  .sp {
    flex: 1;
  }
  .state {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  i {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--text-3);
  }
  i.on {
    background: var(--success);
  }
</style>
