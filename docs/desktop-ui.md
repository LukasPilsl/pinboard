# Desktop UI (Tauri 2)

Layout:

- `desktop/src-tauri`: Rust crate `pinboard-desktop` (GPL-3.0), thin Tauri command glue. Mock commands `list_boards`, `ping` until the `engine` crate lands. Window: title Pinboard, 1280x800, min 960x600.
- `desktop/ui`: Vite + Svelte 5 + TypeScript, plain CSS.
  - `src/styles/tokens.css`: design tokens, light/dark via `:root[data-theme]` CSS variables; `base.css`: reset and animations.
  - `src/lib/api.ts`: backend calls; falls back to mocks when no Tauri runtime is present (plain browser mode).
  - `src/lib/components/*`: small components (StartScreen, BoardCard, Shell, TopBar, AppMenu, SpeedSlider, ModeSwitch, ComponentsPanel, Canvas, StatusBar, IconButton, ThemeToggle, Logo). Add new features as new files here.
  - Fonts: Inter bundled via `@fontsource-variable/inter` (OFL). Icons: `@lucide/svelte` (ISC). Playwright is Apache-2.0, Tauri MIT/Apache-2.0.

Run (from `desktop/ui`, first `npm install`):

- `npm run tauri dev`: desktop app with hot reload (starts Vite on port 1420).
- `npm run build`: type check and production build into `dist/`.
- `npm run shots`: builds, serves the UI in plain browser mode, and writes PNG screenshots (start, shell, menu; light and dark) to `desktop/ui/shots/` (gitignored). One-time: `npx playwright install chromium`. Use these screenshots as the visual feedback loop.

Rust: `cargo build -p pinboard-desktop`, `cargo clippy -p pinboard-desktop -- -D warnings`.
