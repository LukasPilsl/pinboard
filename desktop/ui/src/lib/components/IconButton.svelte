<script lang="ts">
  import type { Component } from 'svelte';

  interface Props {
    icon: Component<any>;
    label: string;
    /** Tooltip when it differs from the accessible label. */
    hint?: string;
    text?: string;
    variant?: 'ghost' | 'primary' | 'danger';
    disabled?: boolean;
    onclick?: () => void;
  }
  let { icon: Icon, label, hint, text, variant = 'ghost', disabled = false, onclick }: Props = $props();
</script>

<button class="ib {variant}" class:has-text={!!text} title={hint ?? label} aria-label={label} {disabled} {onclick}>
  <Icon size={17} strokeWidth={2} />
  {#if text}<span>{text}</span>{/if}
</button>

<style>
  .ib {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    height: 34px;
    min-width: 34px;
    padding: 0 8px;
    border-radius: var(--radius-sm);
    color: var(--text-2);
    font-weight: 550;
    transition: background 0.15s var(--ease), color 0.15s var(--ease), transform 0.1s var(--ease);
  }
  .has-text {
    padding: 0 12px;
  }
  .ib:hover:not(:disabled) {
    background: var(--surface-hover);
    color: var(--text);
  }
  .ib:active:not(:disabled) {
    transform: scale(0.95);
  }
  .ib:disabled {
    opacity: 0.4;
    cursor: default;
  }
  .primary {
    background: var(--accent);
    color: var(--accent-text);
    box-shadow: var(--shadow-sm);
  }
  .primary:hover:not(:disabled) {
    background: var(--accent);
    color: var(--accent-text);
    filter: brightness(1.1);
  }
  .danger:hover:not(:disabled) {
    color: var(--danger);
  }
</style>
