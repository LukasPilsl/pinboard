<script lang="ts">
  import { Copy, Check, ScrollText } from '@lucide/svelte';
  import Logo from './Logo.svelte';
  import LicensesPanel from './LicensesPanel.svelte';
  import { focusTrap } from '../a11y/focusTrap';
  import { updates, openRelease } from '../update/store.svelte';

  let { onclose }: { onclose: () => void } = $props();

  const version = __APP_VERSION__;
  const REPO = 'https://github.com/lukaspilsl/pinboard';
  let licences = $state(false);
  let copied = $state(false);
  let note = $state<'' | 'checking' | 'current' | 'update' | 'error'>('');
  async function checkNow() {
    note = 'checking';
    const r = await updates.check(true);
    note = r.kind;
  }

  function onkey(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      e.preventDefault();
      onclose();
    }
  }
  async function copyRepo() {
    try {
      await navigator.clipboard.writeText(REPO);
      copied = true;
      setTimeout(() => (copied = false), 1500);
    } catch {
      /* clipboard unavailable: the URL stays selectable */
    }
  }
</script>

<svelte:window onkeydown={onkey} />

<div class="scrim" role="presentation" onmousedown={(e) => e.target === e.currentTarget && onclose()}>
  <div
    class="dialog"
    class:wide={licences}
    role="dialog"
    aria-modal="true"
    aria-labelledby="about-title"
    tabindex="-1"
    data-testid="about-dialog"
    use:focusTrap
  >
    {#if licences}
      <LicensesPanel onback={() => (licences = false)} />
    {:else}
      <div class="logo"><Logo variant="horizontal" size={44} /></div>
      <h2 id="about-title">Pinboard — a circuit simulator for Arduino boards</h2>
      <p class="ver" data-testid="about-version">Version {version}</p>

      <dl>
        <dt>Licence</dt>
        <dd data-testid="about-licence">
          Pinboard (desktop app and engine) is free software under the GPL-3.0. The simulation core is licensed MIT OR
          Apache-2.0. This program comes with no warranty.
        </dd>
        <dt>Board art</dt>
        <dd>
          Derived from the Arduino Rev3 hardware design files, &copy; Arduino, licensed CC BY-SA 4.0
          (creativecommons.org/licenses/by-sa/4.0).
        </dd>
        <dt>Source code</dt>
        <dd class="repo">
          <code data-testid="about-repo">{REPO}</code>
          <button type="button" class="icon" onclick={copyRepo} aria-label="Copy source repository link" data-testid="about-copy">
            {#if copied}<Check size={14} />{:else}<Copy size={14} />{/if}
          </button>
        </dd>
      </dl>

      {#if updates.available}
        <div class="upd" data-testid="about-update">
          <div class="row">
            <button type="button" class="ghost" data-testid="about-check-update" disabled={note === 'checking'} onclick={checkNow}>Check for updates</button>
            <span class="res" role="status" data-testid="about-update-result">
              {#if note === 'checking'}Checking…
              {:else if note === 'current'}You are up to date.
              {:else if note === 'update' && updates.result?.kind === 'update'}
                <button type="button" class="link" data-testid="about-update-link" onclick={() => updates.result?.kind === 'update' && void openRelease(updates.result.url)}>Update available: v{updates.result.version}</button>
              {:else if note === 'error'}Could not check for updates.{/if}
            </span>
          </div>
          <label class="opt">
            <input type="checkbox" data-testid="about-update-setting" checked={updates.enabled} onchange={(e) => updates.setEnabled(e.currentTarget.checked)} />
            <span>Check for updates on startup <span class="hint">Contacts api.github.com; no personal data.</span></span>
          </label>
        </div>
      {/if}

      <p class="disclaimer" data-testid="about-disclaimer">
        Arduino is a registered trademark of Arduino S.r.l./Arduino SA. Pinboard is not affiliated with or endorsed by
        Arduino.
      </p>

      <div class="btns">
        <button type="button" class="ghost" data-testid="about-licences" onclick={() => (licences = true)}>
          <ScrollText size={15} />Licences
        </button>
        <button type="button" class="primary" data-testid="about-close" data-autofocus onclick={onclose}>Close</button>
      </div>
    {/if}
  </div>
</div>

<style>
  .scrim {
    position: fixed;
    inset: 0;
    display: grid;
    place-items: center;
    background: rgba(16, 20, 26, 0.45);
    z-index: 100;
  }
  .dialog {
    width: min(480px, calc(100% - 40px));
    max-height: calc(100% - 40px);
    overflow: auto;
    padding: var(--sp-5);
    background: var(--surface);
    color: var(--text);
    border-radius: var(--radius-lg);
    box-shadow: var(--shadow-pop);
    user-select: text;
  }
  .dialog.wide {
    width: min(760px, calc(100% - 40px));
    display: flex;
    flex-direction: column;
    height: min(640px, calc(100% - 40px));
  }
  .logo {
    display: flex;
    justify-content: center;
    margin-bottom: var(--sp-3);
  }
  h2 {
    margin: 0;
    font-size: var(--fs-lg);
    font-weight: 600;
    text-align: center;
  }
  .ver {
    margin: 2px 0 var(--sp-4);
    text-align: center;
    color: var(--text-3);
    font-size: var(--fs-sm);
  }
  dl {
    margin: 0;
    font-size: var(--fs-sm);
    color: var(--text-2);
  }
  dt {
    margin-top: var(--sp-3);
    font-size: var(--fs-xs);
    font-weight: 600;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--text-3);
  }
  dd {
    margin: 3px 0 0;
  }
  .repo {
    display: flex;
    align-items: center;
    gap: var(--sp-2);
  }
  code {
    font-family: var(--font-mono);
    font-size: var(--fs-sm);
    color: var(--text);
  }
  .icon {
    display: inline-grid;
    place-items: center;
    width: 24px;
    height: 24px;
    border-radius: var(--radius-sm);
    color: var(--text-2);
  }
  .icon:hover {
    background: var(--field-hover);
  }
  .disclaimer {
    margin: var(--sp-4) 0 0;
    padding: var(--sp-3);
    background: var(--surface-sunken);
    border-radius: var(--radius-md);
    color: var(--text-2);
    font-size: var(--fs-sm);
  }
  .upd {
    margin-top: var(--sp-4);
    font-size: var(--fs-sm);
    color: var(--text-2);
  }
  .upd .row {
    display: flex;
    align-items: center;
    gap: var(--sp-3);
  }
  .upd .ghost:disabled {
    opacity: 0.6;
  }
  .link {
    color: var(--accent);
    font-weight: 600;
    text-decoration: underline;
  }
  .opt {
    display: flex;
    align-items: flex-start;
    gap: var(--sp-2);
    margin-top: var(--sp-2);
  }
  .opt .hint {
    display: block;
    color: var(--text-3);
  }
  .btns {
    display: flex;
    justify-content: flex-end;
    gap: var(--sp-2);
    margin-top: var(--sp-4);
  }
  .primary,
  .ghost {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: var(--ctl-h);
    padding: 0 var(--sp-3);
    border-radius: var(--radius-md);
    font-weight: 600;
    white-space: nowrap;
  }
  .primary {
    background: var(--accent);
    color: var(--accent-text);
  }
  .primary:hover {
    background: var(--accent-hover);
  }
  .ghost {
    background: var(--field);
    color: var(--text);
  }
  .ghost:hover {
    background: var(--field-hover);
  }
</style>
