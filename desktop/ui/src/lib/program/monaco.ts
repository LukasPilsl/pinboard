// Monaco (MIT) bundled locally through Vite workers: no CDN. Only the base editor worker is
// needed (C/C++ highlighting is a Monarch tokenizer in the main thread).
import * as monaco from 'monaco-editor';
import EditorWorker from 'monaco-editor/editor/editor.worker.js?worker';

(self as unknown as { MonacoEnvironment: monaco.Environment }).MonacoEnvironment = {
  getWorker: () => new EditorWorker(),
};

// Monaco binds Cmd/Ctrl+U to cursor undo, which would swallow the app's Upload shortcut while the
// editor has focus. Drop that default binding so the key reaches the window handler.
monaco.editor.addKeybindingRule({ keybinding: monaco.KeyMod.CtrlCmd | monaco.KeyCode.KeyU, command: '-cursorUndo' });

// Colours follow the Arduino IDE 2 default themes (teal/pink/orange accents).
monaco.editor.defineTheme('pinboard-dark', {
  base: 'vs-dark',
  inherit: true,
  rules: [
    { token: 'comment', foreground: '8a929e' },
    { token: 'keyword', foreground: '7fa8e6' },
    { token: 'keyword.directive', foreground: '7fa8e6' },
    { token: 'type', foreground: '4fc1b8' },
    { token: 'number', foreground: '4fc1b8' },
    { token: 'number.hex', foreground: '4fc1b8' },
    { token: 'string', foreground: 'e8b86a' },
    { token: 'string.include', foreground: 'e8b86a' },
    { token: 'identifier', foreground: 'e6edf0' },
    { token: 'delimiter', foreground: 'e6edf0' },
    { token: 'operator', foreground: 'e6edf0' },
  ],
  colors: {
    'editor.background': '#1a1d21',
    'editor.foreground': '#e7e9ed',
    'editorLineNumber.foreground': '#7f8794',
    'editorLineNumber.activeForeground': '#aab1bc',
    'editor.lineHighlightBackground': '#202429',
    'editor.selectionBackground': '#1f4a4d',
    'editorCursor.foreground': '#e7e9ed',
    'editorIndentGuide.background1': '#2d323a',
    'editorGutter.background': '#1a1d21',
    'scrollbarSlider.background': '#6b748055',
    'editorBracketHighlight.foreground1': '#e7e9ed',
    'editorBracketHighlight.foreground2': '#35b8bd',
    'editorBracketHighlight.foreground3': '#f0b429',
  },
});
monaco.editor.defineTheme('pinboard-light', {
  base: 'vs',
  inherit: true,
  rules: [
    { token: 'comment', foreground: '626b79' },
    { token: 'keyword', foreground: '2c5fb3' },
    { token: 'keyword.directive', foreground: '2c5fb3' },
    { token: 'type', foreground: '0b8a82' },
    { token: 'number', foreground: '0b8a82' },
    { token: 'number.hex', foreground: '0b8a82' },
    { token: 'string', foreground: 'a8650c' },
    { token: 'string.include', foreground: 'a8650c' },
  ],
  colors: {
    'editor.background': '#ffffff',
    'editor.foreground': '#181c23',
    'editorLineNumber.foreground': '#8a929e',
    'editorLineNumber.activeForeground': '#475060',
    'editor.lineHighlightBackground': '#f6f7f9',
    'editorGutter.background': '#ffffff',
    'editorBracketHighlight.foreground1': '#181c23',
    'editorBracketHighlight.foreground2': '#00757b',
    'editorBracketHighlight.foreground3': '#8a5a00',
  },
});

export { monaco };
