<script lang="ts">
  import { Cable } from '@lucide/svelte';
  import { serialUi, toggleSerialPanel } from './serialUi.svelte';
</script>

<button class="ide" data-testid="ide-button" data-serial-trigger aria-label="Arduino IDE connection" aria-haspopup="dialog" aria-expanded={serialUi.open} class:on={serialUi.open} title="Connect the Arduino IDE 2.x to this board" onclick={toggleSerialPanel}>
  <Cable size={16} strokeWidth={1.75} /><span>Arduino IDE</span>
</button>

<style>
  .ide {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: var(--ctl-h);
    padding: 0 var(--sp-3);
    border-radius: var(--radius-md);
    color: var(--text-2);
    font-size: var(--fs-md);
    font-weight: 500;
    transition: background var(--dur) var(--ease), color var(--dur) var(--ease);
  }
  .ide span {
    white-space: nowrap;
  }
  /* Narrow windows keep the icon (the aria-label and tooltip still name it). */
  @media (max-width: 1100px) {
    .ide span {
      display: none;
    }
    .ide {
      padding: 0 6px;
    }
  }
  .ide:hover {
    background: var(--surface-hover);
    color: var(--text);
  }
  .ide.on {
    background: var(--accent-soft);
    color: var(--accent);
  }
</style>
