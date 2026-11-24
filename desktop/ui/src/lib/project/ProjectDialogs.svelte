<script lang="ts">
  import { FolderOpen, Cpu } from '@lucide/svelte';
  import { dialogPickFolder } from '../api';
  import { session } from './session.svelte';
  import { parentOf, previewPath, validateForm, validateName } from './validate';

  const d = $derived(session.dialog);
  const mode = $derived(d && d.kind !== 'confirm' ? d.kind : null);

  let name = $state('');
  let description = $state('');
  let location = $state('');
  let touched = $state(false);
  let backendError = $state('');
  let busy = $state(false);
  let lastKey = '';

  // Reset the form each time a dialog opens.
  $effect(() => {
    const key = mode ?? '';
    if (key === lastKey) return;
    lastKey = key;
    if (!mode) return;
    touched = false;
    backendError = '';
    busy = false;
    name = mode === 'rename' ? (session.info?.name ?? '') : mode === 'saveas' ? `${session.info?.name ?? ''}-copy` : '';
    description = session.info?.description ?? '';
    location = mode === 'saveas' && session.info ? parentOf(session.info.dir) : (location || '');
    if (mode === 'save' && !location) void defaultLocation();
  });
  async function defaultLocation() {
    // Remember the last used parent folder, else leave empty for the user to browse.
    try {
      location = localStorage.getItem('pinboard.lastLocation') ?? '';
    } catch {
      /* ignore */
    }
  }

  const nameError = $derived(mode === 'rename' ? validateName(name) : (validateForm({ name, location })?.field === 'name' ? validateForm({ name, location })!.message : null));
  const locError = $derived(mode === 'rename' ? null : validateForm({ name, location })?.field === 'location' ? validateForm({ name, location })!.message : null);
  const invalid = $derived(mode === 'rename' ? !!validateName(name) : !!validateForm({ name, location }));
  const showName = $derived((touched || name.length > 0) && nameError);
  const title = $derived(mode === 'rename' ? 'Rename project' : mode === 'saveas' ? 'Save project as' : 'Save project');
  const cta = $derived(mode === 'rename' ? 'Rename' : mode === 'saveas' ? 'Save copy' : 'Save project');
  const boardLabel = $derived(session.board ? `${session.board.name} (${session.board.mcu})` : '');

  async function browse() {
    const p = await dialogPickFolder();
    if (p) {
      location = p;
      backendError = '';
    }
  }
  async function submit(e?: Event) {
    e?.preventDefault();
    touched = true;
    if (invalid || busy) return;
    busy = true;
    const err = mode === 'rename' ? await session.commitRename(name) : await session.commitSave(name, description, location);
    busy = false;
    if (err) backendError = err;
    else
      try {
        localStorage.setItem('pinboard.lastLocation', location);
      } catch {
        /* ignore */
      }
  }
  const onkey = (e: KeyboardEvent) => {
    if (e.key === 'Escape') session.closeDialog();
  };
</script>

<svelte:window onkeydown={onkey} />

{#if mode}
  <div class="scrim" role="presentation" onmousedown={(e) => e.target === e.currentTarget && session.closeDialog()}>
    <div class="dialog" role="dialog" aria-modal="true" aria-labelledby="pd-title" tabindex="-1" data-testid="save-dialog">
    <form onsubmit={submit} novalidate>
      <h2 id="pd-title">{title}</h2>

      {#if mode !== 'rename'}
        <div class="field">
          <span class="label">Controller</span>
          <div class="ctrl"><Cpu size={15} />{boardLabel}</div>
        </div>
      {/if}

      <label class="field">
        <span class="label">Name</span>
        <input
          class:bad={showName}
          bind:value={name}
          oninput={() => (backendError = '')}
          onblur={() => (touched = true)}
          placeholder="MyProject"
          data-testid="project-name"
          autocomplete="off"
          spellcheck="false"
        />
        <span class="msg" class:err={showName} data-testid="name-error">{showName ? nameError : 'Letters, digits, _ and - only.'}</span>
      </label>

      {#if mode !== 'rename'}
        <label class="field">
          <span class="label">Description <em>optional</em></span>
          <input bind:value={description} placeholder="What does this circuit do?" data-testid="project-description" autocomplete="off" />
        </label>

        <div class="field">
          <label class="label" for="pd-loc">Location</label>
          <div class="row">
            <input id="pd-loc" bind:value={location} oninput={() => (backendError = '')} placeholder="Choose a folder" data-testid="project-location" autocomplete="off" spellcheck="false" />
            <button type="button" class="ghost" onclick={browse} data-testid="browse"><FolderOpen size={15} />Browse</button>
          </div>
          {#if touched && locError}<span class="msg err" data-testid="location-error">{locError}</span>{/if}
        </div>

        <p class="preview" data-testid="preview">
          Will create <code>{previewPath(location || '<Location>', name)}</code>
        </p>
      {/if}

      {#if backendError}<p class="fail" role="alert" data-testid="backend-error">{backendError}</p>{/if}

      <div class="btns">
        <button type="button" class="ghost" onclick={() => session.closeDialog()}>Cancel</button>
        <button type="submit" class="primary" disabled={busy} data-testid="save-submit">{cta}</button>
      </div>
    </form>
    </div>
  </div>
{/if}

{#if d?.kind === 'confirm'}
  <div class="scrim" role="presentation">
    <div class="dialog small" role="alertdialog" aria-modal="true" aria-labelledby="cd-title" data-testid="confirm-dialog">
      <h2 id="cd-title">Save changes to {session.name}?</h2>
      <p class="body">Your changes will be lost if you continue without saving.</p>
      <div class="btns">
        <button type="button" class="ghost" onclick={() => session.confirm('cancel')}>Cancel</button>
        <button type="button" class="ghost danger" onclick={() => session.confirm('discard')} data-testid="discard">Don't save</button>
        <button type="button" class="primary" onclick={() => session.confirm('save')} data-testid="confirm-save">Save</button>
      </div>
    </div>
  </div>
{/if}

<style>
  .scrim {
    position: fixed;
    inset: 0;
    display: grid;
    place-items: center;
    background: rgba(12, 14, 22, 0.42);
    backdrop-filter: blur(2px);
    z-index: 100;
    animation: fade-up 0.18s var(--ease);
  }
  .dialog {
    width: min(480px, calc(100% - 40px));
    padding: 24px 26px 20px;
    background: var(--surface);
    color: var(--text);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    box-shadow: var(--shadow-lg);
    user-select: text;
  }
  .dialog.small {
    width: min(420px, calc(100% - 40px));
  }
  h2 {
    margin: 0 0 16px;
    font-size: 18px;
    font-weight: 650;
    letter-spacing: -0.01em;
  }
  .body {
    margin: -6px 0 20px;
    color: var(--text-2);
    font-size: 13.5px;
  }
  .field {
    display: flex;
    flex-direction: column;
    gap: 5px;
    margin-bottom: 14px;
  }
  .label {
    font-size: 11px;
    font-weight: 650;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--text-3);
  }
  .label em {
    font-style: normal;
    text-transform: none;
    letter-spacing: 0;
    font-weight: 500;
    margin-left: 4px;
  }
  input {
    height: 38px;
    width: 100%;
    padding: 0 12px;
    background: var(--surface-2);
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    outline: none;
    transition: border-color 0.15s var(--ease), box-shadow 0.15s var(--ease);
  }
  input:focus {
    border-color: var(--accent);
    box-shadow: 0 0 0 3px var(--accent-soft);
  }
  input.bad {
    border-color: var(--danger);
    box-shadow: 0 0 0 3px color-mix(in srgb, var(--danger) 18%, transparent);
  }
  .msg {
    min-height: 16px;
    font-size: 12px;
    color: var(--text-3);
  }
  .msg.err,
  .fail {
    color: var(--danger);
  }
  .ctrl {
    display: flex;
    align-items: center;
    gap: 8px;
    height: 38px;
    padding: 0 12px;
    border-radius: var(--radius-sm);
    background: var(--accent-soft);
    color: var(--text);
    font-weight: 600;
  }
  .ctrl :global(svg) {
    color: var(--accent);
  }
  .row {
    display: flex;
    gap: 8px;
  }
  .preview {
    margin: 2px 0 14px;
    padding: 10px 12px;
    border-radius: var(--radius-sm);
    background: var(--surface-2);
    color: var(--text-2);
    font-size: 12.5px;
    overflow-wrap: anywhere;
  }
  code {
    font-family: 'JetBrains Mono', 'SF Mono', Menlo, Consolas, monospace;
    font-size: 12px;
    color: var(--text);
  }
  .fail {
    margin: 0 0 14px;
    font-size: 12.5px;
  }
  .btns {
    display: flex;
    justify-content: flex-end;
    gap: 10px;
    margin-top: 6px;
  }
  .primary,
  .ghost {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 36px;
    padding: 0 18px;
    border-radius: var(--radius-pill);
    font-weight: 600;
    white-space: nowrap;
  }
  .primary {
    background: var(--accent);
    color: var(--accent-text);
  }
  .primary:hover {
    filter: brightness(1.08);
  }
  .primary:disabled {
    opacity: 0.6;
  }
  .ghost {
    border: 1px solid var(--border);
    color: var(--text);
  }
  .ghost:hover {
    background: var(--surface-hover);
  }
  .ghost.danger:hover {
    color: var(--danger);
  }
</style>
