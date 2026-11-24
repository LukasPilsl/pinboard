// Monaco (MIT) bundled locally through Vite workers: no CDN. Only the base editor worker is
// needed (C/C++ highlighting is a Monarch tokenizer in the main thread).
import * as monaco from 'monaco-editor';
import EditorWorker from 'monaco-editor/editor/editor.worker.js?worker';

(self as unknown as { MonacoEnvironment: monaco.Environment }).MonacoEnvironment = {
  getWorker: () => new EditorWorker(),
};

// Colours follow the Arduino IDE 2 default themes (teal/pink/orange accents).
monaco.editor.defineTheme('pinboard-dark', {
  base: 'vs-dark',
  inherit: true,
  rules: [
    { token: 'comment', foreground: '7e8c92' },
    { token: 'keyword', foreground: 'd98fd6' },
    { token: 'keyword.directive', foreground: 'd98fd6' },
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
    'editor.background': '#1f272c',
    'editor.foreground': '#e6edf0',
    'editorLineNumber.foreground': '#6c7a81',
    'editorLineNumber.activeForeground': '#c3cdd2',
    'editor.lineHighlightBackground': '#252e34',
    'editor.selectionBackground': '#2f5559',
    'editorCursor.foreground': '#e6edf0',
    'editorIndentGuide.background1': '#33414a',
    'editorGutter.background': '#1f272c',
    'scrollbarSlider.background': '#52636c55',
  },
});
monaco.editor.defineTheme('pinboard-light', {
  base: 'vs',
  inherit: true,
  rules: [
    { token: 'comment', foreground: '7b8a90' },
    { token: 'keyword', foreground: 'a8449f' },
    { token: 'keyword.directive', foreground: 'a8449f' },
    { token: 'type', foreground: '0b8a82' },
    { token: 'number', foreground: '0b8a82' },
    { token: 'number.hex', foreground: '0b8a82' },
    { token: 'string', foreground: 'a8650c' },
    { token: 'string.include', foreground: 'a8650c' },
  ],
  colors: {
    'editor.background': '#ffffff',
    'editor.foreground': '#1f2a30',
    'editorLineNumber.foreground': '#9aa7ad',
    'editorLineNumber.activeForeground': '#44525a',
    'editor.lineHighlightBackground': '#f3f6f7',
    'editorGutter.background': '#ffffff',
  },
});

export { monaco };
