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

<button class="ib {variant}" class:has-text={!!text} title={hint ?? label} aria-label={label} {disabled} {onclick}>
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
    border-radius: var(--radius-sm);
    color: var(--text-2);
    font-size: var(--fs-md);
    font-weight: 500;
  }
  .has-text {
    padding: 0 10px;
  }
  .ib:hover:not(:disabled) {
    background: var(--surface-hover);
    color: var(--text);
  }
  .ib:disabled {
    opacity: 0.4;
    cursor: default;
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
  .danger:hover:not(:disabled) {
    color: var(--danger);
  }
</style>
