# Pinboard logo

Palette: navy `#0B1F33`, teal `#00979D`, amber `#FFB000`.

| File | Use |
|------|-----|
| `logo-mark.svg` | Layers mark only, transparent background |
| `logo-horizontal.svg` | Mark + wordmark, wide lockup (README, start screen) |
| `logo-stacked.svg` | Mark above wordmark, square |

The wordmark is outlined paths (no `<text>`, no font dependency), set in
JetBrains Mono Bold, with the amber "i". JetBrains Mono is licensed under the
SIL Open Font License 1.1 (`OFL-JetBrainsMono.txt`); the OFL permits using
glyph outlines in artwork. The app icons in `desktop/src-tauri/icons/` use the mark
only on a white rounded square (the wordmark is unreadable at small sizes).
The in-app copy is `desktop/ui/src/lib/components/Logo.svelte` (themed for dark mode).
