<script lang="ts">
  import { tick } from 'svelte';
  import { ChevronDown } from '@lucide/svelte';
  import { serial } from './serialStore.svelte';
  import { LINE_ENDINGS, type LineEnding } from './serial';

  let box: HTMLDivElement;
  let msg = $state('');

  $effect(() => {
    serial.lines.length;
    serial.partial;
    if (serial.autoscroll) tick().then(() => box && (box.scrollTop = box.scrollHeight));
  });

  async function send() {
    if (!serial.connected) return;
    await serial.send(msg);
    msg = '';
  }
</script>

<div class="mon" data-testid="serial-monitor">
  <div class="top">
    {#if serial.connected}
      <input
        class="msg"
        placeholder="Message (Enter to send message to the virtual board)"
        bind:value={msg}
        onkeydown={(e) => e.key === 'Enter' && send()}
        aria-label="Message"
      />
    {:else}
      <div class="bar" data-testid="serial-status">Not connected. Upload a sketch to the virtual board to connect.</div>
    {/if}
    <label class="sel">
      <select bind:value={serial.ending} aria-label="Line ending">
        {#each LINE_ENDINGS as e}<option value={e.id}>{e.label}</option>{/each}
      </select><ChevronDown size={12} />
    </label>
  </div>
  <div class="lines" bind:this={box}>
    {#each serial.lines as l}<div>{l || ' '}</div>{/each}
    {#if serial.partial}<div>{serial.partial}</div>{/if}
  </div>
</div>

<style>
  .mon { display: flex; flex-direction: column; height: 100%; background: var(--p-console); }
  .top { display: flex; gap: 6px; padding: 6px 6px 4px 6px; }
  .bar {
    flex: 1; background: var(--p-chip); color: var(--p-text); padding: 4px 8px;
    font-size: 12.5px; border-radius: var(--radius-sm); border: 1px solid var(--p-border);
  }
  .msg {
    flex: 1; height: 26px; padding: 0 8px; font-size: 12.5px; color: var(--p-text);
    background: var(--p-input); border: 1px solid var(--p-border); border-radius: var(--radius-sm); outline: none;
  }
  .msg:focus { border-color: var(--p-teal); }
  .sel { position: relative; display: flex; align-items: center; color: var(--p-text); }
  .sel :global(svg) { position: absolute; right: 6px; pointer-events: none; }
  select {
    appearance: none; height: 26px; padding: 0 22px 0 8px; font: 12.5px var(--p-font);
    color: var(--p-text); background: var(--p-input); border: 1px solid var(--p-border); border-radius: var(--radius-sm);
  }
  .lines {
    flex: 1; overflow: auto; padding: 4px 12px; font: 12.5px/1.55 var(--mono); color: var(--p-text);
    user-select: text;
  }
  .lines div { white-space: pre-wrap; }
</style>
