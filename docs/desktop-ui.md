# Desktop UI (Tauri 2)

Layout:

- `desktop/src-tauri`: Rust crate `pinboard-desktop` (GPL-3.0), thin Tauri command glue. Commands `list_boards`, `ping` (mock) and `get_board(id)` (board.toml parsed + art.json, embedded with include_str! from `boards/`) until the `engine` crate lands. Window: title Pinboard, 1280x800, min 960x600.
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

## Board canvas (`src/lib/components/canvas/`)

- `Canvas.svelte`: SVG pan/zoom. World units are mm; the viewBox is derived from the view (`viewport.ts`: `toScreen`, `toWorld`, `zoomAt`, `fitRect`, `gridPitch`), so vector art and text are re-rasterised, never CSS-scaled. Wheel/pinch zooms toward the cursor, drag pans, `pinboard:fit` window event (top bar Fit) refits. Exports via `bind:this`: `fit()`, `pinAt(wx, wy)`, `getPins()`, `screenToWorld()`, `zoomBy()`.
- `pins.ts`: `boardPins(data)` gives every header pin in world mm (y down, same frame as art.json; board.toml y is flipped with `height_mm - y`), `pinAt(pins, wx, wy, radius)` hit-test, tooltip text (e.g. `D13`, `PB7 / SCK / LED_BUILTIN`). ICSP pins are not listed in board.toml and have no hit target; Mega has 86 listed header pins.
- `BoardArt.svelte` + `artStyle.ts`: unified style (per-board palette, soft shadow, sockets with gold pins, one silkscreen stroke). Pin-name labels are dropped (tooltip instead); only section/identity labels remain, hidden below 4.5 px, nudged away from mounting holes. `Led.svelte`: on-board L/TX/RX/ON, `lit` prop (`leds` map by name).
- Browser mode: `getBoard` in `api.ts` imports `boards/*/board.toml|art.json` via the `@boards` vite alias (one source) and parses TOML with smol-toml (BSD-3).
- Tests: `npm test` (vitest, viewport and pin hit-testing). `npm run shots` also writes `shots/board-<uno|mega2560>-<light|dark>-{fit,z2,z3,z9}.png`.
