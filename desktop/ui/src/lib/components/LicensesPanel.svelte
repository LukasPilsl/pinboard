<script lang="ts">
  import { ArrowLeft } from '@lucide/svelte';

  let { onback }: { onback: () => void } = $props();

  // The texts ship inside the app bundle (no network): repo-root legal files and Monaco's notices.
  const DOCS = [
    { id: 'third-party', label: 'Third-party licences', load: () => import('@legal/THIRD_PARTY_LICENSES.md?raw') },
    { id: 'notice', label: 'Notice', load: () => import('@legal/NOTICE?raw') },
    { id: 'gpl', label: 'GPL-3.0', load: () => import('@legal/LICENSE?raw') },
    { id: 'lgpl', label: 'LGPL-2.1 (firmware)', load: () => import('@legal/licenses/LGPL-2.1.txt?raw') },
    { id: 'avr-libc', label: 'avr-libc (firmware)', load: () => import('@legal/licenses/avr-libc-LICENSE.txt?raw') },
    { id: 'monaco', label: 'Monaco Editor', load: () => import('@monaco/ThirdPartyNotices.txt?raw') },
  ] as const;

  let active = $state<(typeof DOCS)[number]['id']>('third-party');
  let text = $state('Loading…');

  $effect(() => {
    const doc = DOCS.find((d) => d.id === active)!;
    let live = true;
    text = 'Loading…';
    doc.load().then(
      (m) => live && (text = m.default),
      () => live && (text = 'Could not load this text.'),
    );
    return () => (live = false);
  });
</script>

<div class="head">
  <button type="button" class="back" onclick={onback} data-testid="licences-back"><ArrowLeft size={15} />Back</button>
  <h2 id="about-title">Third-party licences</h2>
</div>

<div class="tabs" role="group" aria-label="Licence texts">
  {#each DOCS as d (d.id)}
    <button
      type="button"
      class:on={active === d.id}
      aria-pressed={active === d.id}
      data-testid={`licences-tab-${d.id}`}
      onclick={() => (active = d.id)}>{d.label}</button
    >
  {/each}
</div>

<!-- Scrollable region: focusable so keyboard users can scroll it. -->
<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
<pre class="text" tabindex="0" aria-label="Licence text" data-testid="licences-text">{text}</pre>

<style>
  .head {
    display: flex;
    align-items: center;
    gap: var(--sp-3);
    margin-bottom: var(--sp-3);
  }
  h2 {
    margin: 0;
    font-size: var(--fs-lg);
    font-weight: 600;
  }
  .back {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    height: var(--ctl-h);
    padding: 0 var(--sp-3);
    border-radius: var(--radius-md);
    background: var(--field);
    font-weight: 600;
  }
  .back:hover {
    background: var(--field-hover);
  }
  .tabs {
    display: flex;
    flex-wrap: wrap;
    gap: var(--sp-1);
    margin-bottom: var(--sp-3);
  }
  .tabs button {
    height: 26px;
    padding: 0 var(--sp-3);
    border-radius: var(--radius-pill);
    background: var(--field);
    color: var(--text-2);
    font-size: var(--fs-sm);
  }
  .tabs button:hover {
    background: var(--field-hover);
  }
  .tabs button.on {
    background: var(--accent-soft);
    color: var(--accent);
    font-weight: 600;
  }
  .text {
    flex: 1;
    min-height: 0;
    margin: 0;
    overflow: auto;
    padding: var(--sp-3);
    background: var(--surface-sunken);
    border-radius: var(--radius-md);
    font-family: var(--font-mono);
    font-size: var(--fs-xs);
    line-height: 1.45;
    color: var(--text-2);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
</style>
