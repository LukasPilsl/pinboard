<script lang="ts">
  import { tick } from 'svelte';
  import { build } from './buildStore.svelte';
  import { toolchainStatus } from './programApi';
  import { Copy } from '@lucide/svelte';

  let { onrecheck }: { onrecheck: () => void } = $props();
  let box: HTMLDivElement;
  let help = $state<string[]>([]);
  let cmd = $state('arduino-cli core install arduino:avr');

  $effect(() => {
    build.lines.length;
    tick().then(() => box && (box.scrollTop = box.scrollHeight));
  });
  $effect(() => {
    if (build.setup) toolchainStatus().then((t) => {
      cmd = t.install_cmd;
      help = t.help.length ? t.help : [];
    });
  });
</script>

<div class="out" bind:this={box} data-testid="output-pane">
  {#each build.lines as l}
    <div class={l.kind}>{l.text || ' '}</div>
  {/each}
  {#if build.setup}
    <div class="setup" role="alert" data-testid="setup-help">
      <strong>{build.setup === 'cli_missing' ? 'Arduino CLI not found' : 'Install the Arduino AVR core'}</strong>
      {#each help.filter((h) => h !== cmd) as h}<p>{h}</p>{/each}
      {#if build.setup === 'core_missing'}
        <p class="cmd"><code>{cmd}</code>
          <button title="Copy command" aria-label="Copy command" onclick={() => navigator.clipboard?.writeText(cmd)}><Copy size={13} /></button>
        </p>
      {/if}
      <button class="recheck" onclick={onrecheck}>Re-check</button>
    </div>
  {/if}
</div>

<style>
  .out {
    height: 100%;
    overflow: auto;
    padding: 8px 14px;
    font: 12.5px/1.55 var(--mono);
    background: var(--p-console);
    user-select: text;
  }
  .out div {
    white-space: pre-wrap;
    color: var(--p-text);
  }
  .err { color: var(--p-err) !important; }
  .warn { color: var(--p-warn) !important; }
  .info { color: var(--p-text-dim) !important; }
  .ok { color: var(--p-teal) !important; }
  .setup {
    margin-top: 10px;
    padding: 12px 14px;
    background: var(--field);
    border-radius: var(--radius-lg);
    font: 12.5px/1.5 var(--p-font);
    max-width: 640px;
  }
  .setup strong { color: var(--p-warn); }
  .setup p { margin: 4px 0; }
  code { font-family: var(--mono); background: var(--p-chip); padding: 2px 6px; border-radius: var(--radius-sm); }
  .cmd { display: flex; align-items: center; gap: 6px; }
  .cmd button { display: grid; place-items: center; padding: 4px; color: var(--p-text-dim); }
  .recheck {
    margin-top: 6px;
    padding: 4px 14px;
    background: var(--accent-soft);
    border-radius: var(--radius-pill);
    color: var(--p-teal);
    font-weight: 600;
  }
</style>
