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

<div class="editor" bind:this={host} data-testid="editor"></div>

<style>
  .editor {
    width: 100%;
    height: 100%;
    min-height: 0;
  }
</style>
