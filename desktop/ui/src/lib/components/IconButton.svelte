<script lang="ts">
  import type { Component } from 'svelte';

  interface Props {
    icon: Component<any>;
    label: string;
    /** Tooltip when it differs from the accessible label. */
    hint?: string;
    text?: string;
    variant?: 'ghost' | 'primary' | 'run' | 'danger';
    disabled?: boolean;
    onclick?: () => void;
  }
  let { icon: Icon, label, hint, text, variant = 'ghost', disabled = false, onclick }: Props = $props();
</script>

<button class="ib {variant}" class:has-text={!!text} title={hint ?? label} aria-label={label} {disabled} aria-disabled={disabled || undefined} {onclick}>
  <Icon size={16} strokeWidth={1.75} />
  {#if text}<span>{text}</span>{/if}
</button>

<style>
  .ib {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    height: var(--ctl-h);
    min-width: var(--ctl-h);
    padding: 0 6px;
    border-radius: var(--radius-md);
    color: var(--text-2);
    transition: background var(--dur) var(--ease), color var(--dur) var(--ease);
    font-size: var(--fs-md);
    font-weight: 500;
  }
  .has-text {
    padding: 0 var(--sp-3);
  }
  .ib:hover:not(:disabled) {
    background: var(--surface-hover);
    color: var(--text);
  }
  .ib:disabled {
    opacity: 0.4;
    cursor: not-allowed;
  }
  .primary {
    background: var(--accent);
    color: var(--accent-text);
  }
  .primary:hover:not(:disabled) {
    background: var(--accent-hover);
    color: var(--accent-text);
  }
  .run {
    background: var(--success);
    color: var(--accent-text);
  }
  .run:hover:not(:disabled) {
    background: var(--success);
    color: var(--accent-text);
    filter: brightness(0.92);
  }
  /* A dimmed green is a pale mint with washed-out white text; disabled Run is a flat tonal control instead. */
  .run:disabled {
    opacity: 1;
    background: var(--field);
    color: var(--text-3);
  }
  .danger:hover:not(:disabled) {
    color: var(--danger);
  }
</style>
