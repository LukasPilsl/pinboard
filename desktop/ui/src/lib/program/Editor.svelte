<script lang="ts">
  import { onMount } from 'svelte';
  import type * as M from 'monaco-editor';
  import { theme } from '../theme.svelte';
  import { languageFor } from './files';

  interface Props {
    path: string;
    text: string;
    readonly?: boolean;
    reveal?: { line: number; col: number; n: number } | null;
    onedit: (text: string) => void;
    onsave: () => void;
    oncursor?: (line: number, col: number) => void;
  }
  let { path, text, readonly = false, reveal = null, onedit, onsave, oncursor }: Props = $props();

  let host: HTMLDivElement;
  // Keyboard focus ring only. :focus-visible cannot tell a mouse click from a Tab (text fields always match
  // it), so track the last input modality: any keydown means keyboard, a pointerdown means pointer.
  // Focus entering the editor shows the ring only when the modality is keyboard.
  let ring = $state(false);
  let byKeyboard = false;
  let mod: typeof import('./monaco') | null = $state(null);
  let editor: M.editor.IStandaloneCodeEditor | null = null;
  const models = new Map<string, M.editor.ITextModel>();

  function modelFor(p: string, initial: string) {
    let m = models.get(p);
    if (!m) {
      m = mod!.monaco.editor.createModel(initial, languageFor(p));
      models.set(p, m);
    }
    return m;
  }

  onMount(() => {
    let disposed = false;
    const onKey = () => (byKeyboard = true);
    const onPointer = () => ((byKeyboard = false), (ring = false));
    const onIn = () => (ring = byKeyboard);
    const onOut = () => (ring = false);
    window.addEventListener('keydown', onKey, true);
    window.addEventListener('pointerdown', onPointer, true);
    host.addEventListener('focusin', onIn);
    host.addEventListener('focusout', onOut);
    import('./monaco').then((m) => {
      if (disposed) return;
      mod = m;
      editor = m.monaco.editor.create(host, {
        model: modelFor(path, text),
        theme: theme.value === 'dark' ? 'pinboard-dark' : 'pinboard-light',
        fontFamily: "'JetBrains Mono', 'SF Mono', Menlo, Consolas, 'DejaVu Sans Mono', monospace",
        fontSize: 14,
        lineHeight: 22,
        minimap: { enabled: false },
        automaticLayout: true,
        scrollBeyondLastLine: false,
        renderLineHighlight: 'line',
        guides: { indentation: true },
        padding: { top: 8 },
        overviewRulerLanes: 0,
        readOnly: readonly,
        tabSize: 2,
        bracketPairColorization: { enabled: false },
        matchBrackets: 'never',
      });
      editor.onDidChangeModelContent(() => {
        const mdl = editor!.getModel();
        if (mdl) onedit(mdl.getValue());
      });
      editor.onDidChangeCursorPosition((e) => oncursor?.(e.position.lineNumber, e.position.column));
      editor.addCommand(m.monaco.KeyMod.CtrlCmd | m.monaco.KeyCode.KeyS, () => onsave());
    });
    return () => {
      disposed = true;
      window.removeEventListener('keydown', onKey, true);
      window.removeEventListener('pointerdown', onPointer, true);
      host.removeEventListener('focusin', onIn);
      host.removeEventListener('focusout', onOut);
      editor?.dispose();
      models.forEach((x) => x.dispose());
    };
  });

  $effect(() => {
    if (!editor || !mod) return;
    const m = modelFor(path, text);
    if (editor.getModel() !== m) editor.setModel(m);
  });
  $effect(() => {
    // External change to the same file (e.g. reload); ignore echoes of our own edits.
    if (!editor || !mod) return;
    const m = models.get(path);
    if (m && m.getValue() !== text) m.setValue(text);
  });
  $effect(() => {
    mod?.monaco.editor.setTheme(theme.value === 'dark' ? 'pinboard-dark' : 'pinboard-light');
  });
  $effect(() => {
    editor?.updateOptions({ readOnly: readonly });
  });
  $effect(() => {
    if (reveal && editor) {
      editor.revealLineInCenter(reveal.line);
      editor.setPosition({ lineNumber: reveal.line, column: Math.max(1, reveal.col) });
      editor.focus();
    }
  });
</script>

<div class="editor" class:ring bind:this={host} data-testid="editor"></div>

<style>
  .editor {
    width: 100%;
    height: 100%;
    min-height: 0;
  }
  /* Monaco paints its own 1 px focus outline (.monaco-editor [tabindex]:focus); the shared ring replaces it */
  .editor :global(.monaco-editor *:focus) {
    outline: none !important;
  }
  /* Monaco paints over the host's outline and the neighbours (rail, tabs, viewport edge) hide an outward
     one, so the keyboard ring is an overlay drawn inside the editor, clear of the neighbours' edges.
     It takes no pointer events. */
  .editor {
    position: relative;
  }
  .editor.ring::after {
    content: '';
    position: absolute;
    inset: calc(var(--focus-w) + var(--focus-gap));
    pointer-events: none;
    box-sizing: border-box;
    border: var(--focus-w) solid var(--accent);
  }
</style>
