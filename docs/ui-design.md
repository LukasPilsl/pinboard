# UI design system and app shell (egui, superseded)

> The current visual system (tokens, flat/teal) is documented in `docs/desktop-ui.md`, section "Visual system".

> **Superseded.** This describes the egui design of the old `app/` crate, removed in Phase 8 (ROADMAP T9).
> The current design (tokens, layout, components) is in `docs/desktop-ui.md`. The text below is kept
> as history only and no longer matches any code in the repo.

Look: Arduino IDE 2.x imitation (layout, dark/light, teal accent). No logos, icons or code
copied; icons are drawn with the egui painter (`ui/icons.rs`). Fonts: egui's bundled defaults
(nothing embedded), text styles Small 11 / Body 13.5 / Button 13.5 / Heading 16 / Mono 13.

## Tokens (`ui/theme.rs`, `Tokens::dark()` / `Tokens::light()`)

| token | dark | light | use |
|---|---|---|---|
| bg | #1B1F23 | #FFFFFF | window, canvas |
| panel | #242A2E | #F2F5F6 | toolbar, side panels, status bar |
| panel_alt | #2D353A | #E4EAEB | hover, inputs, tab hover |
| border | #3B454B | #C3CFD1 | strokes |
| text / text_dim | #DAE3E3 / #9FADAF | #1F2A2C / #4F5D60 | labels |
| accent / accent_hover | #00B5B8 / #2CCFD2 | #00717A / #005459 | primary buttons, active tab underline |
| on_accent | #0B1416 | #FFFFFF | text on accent |
| danger / warn / ok | #FF8A80 / #F2B84B / #6FD99A | #B3261E / #7A4F00 / #1B6E3A | status |
| editor_bg, line_number | #1E2327, #9AA8AA | #FFFFFF, #596769 | code view |

All text/surface pairs are tested for WCAG contrast >= 4.5:1 (`theme::tests`). `theme::apply(ctx,
&tokens)` sets Visuals, spacing, rounding (6 pt widgets, 8 pt windows), text styles and slim
floating scrollbars, and stores the tokens in the context: widgets read them with
`theme::tokens(ctx)`. It runs only when the theme choice changes. Helpers: `primary_button`
(teal pill), `panel_frame`, `central_frame`, `icons::round_button` (Verify/Upload),
`icons::flat_button` (rail, toggles), `shell::tab_strip`, `shell::mode_switch`.
Constants: `RAIL_W` 48, `TOOLBAR_H` 44, `STATUS_H` 24.

## Layout map

```
Build                                         Program
+------------------------------------------+  +---+--------------------------------------+
| Pinboard [Build|Program] board Run.. sun |  | Pinboard [Build|Program] (v)(>) board.. magnifier plot sun |
+--------+---------------------------------+  +---+------+-------------------------------+
| palette|            canvas               |  |rail| side | tab strip: sketch.ino         |
| +props |                                 |  |    |panel | read-only code + line numbers |
|        +---------------------------------+  |    |      +-------------------------------+
|        | serial drawer (status button)   |  |    |      | Output|Problems|Monitor|Plotter|
+--------+---------------------------------+  +----+------+-------------------------------+
| status: time, speed, errors   [Serial v] |  | status: ...   board/port      [Serial v] |
+------------------------------------------+  +--------------------------------------------+
```

Known deviation: the right "Inspector" panel is not split out. The properties of the selected
part are drawn inside `ui/palette.rs::show` (private `properties`), which belongs to another
worker; once exported, mount it in a right `SidePanel` in `App::build_body`.

## Model and persistence

- `ShellLayout::for_mode(mode, &PanelPrefs, window)` (`ui/shell.rs`) is pure: panels collapse
  below 900 pt width, the drawer hides below 420 pt height, sizes are clamped (side <= 40% of
  width, drawer <= 50% of height), NaN/0/huge windows are safe.
- `AppState { mode, theme, panels }` plus `Settings` (settings.json, additive fields) remember
  mode, theme and panel sizes. A corrupt file gives defaults; sizes are sanitized on load.
  Settings are not rewritten while the pointer is down (panel drags).
- Switching mode only changes `AppState::mode`. The emulator thread, the snapshot poll and the
  canvas state run every frame regardless of the mode.
- Shortcuts: Cmd/Ctrl+1 Build, Cmd/Ctrl+2 Program. Theme toggle: sun/moon at the toolbar's right.
- Toasts: `shell::push_toast(state, ctx, text)`, 3 s, bottom right.

## Extension points (Program mode, `ui/program/`)

| file | replace / fill |
|---|---|
| `toolbar.rs` | Verify/Upload handlers (now toast `Compile backend not connected yet`), board/port list |
| `sidebar.rs` | Sketchbook, Examples, Boards panels; loaded-program info (`ui/code.rs`) sits below |
| `editor.rs` | the whole editor (tabs, editing, save); keep the `shell::tab_strip` call |
| `console.rs` | Output / Problems bodies (compile worker) |
| `monitor.rs` | Serial Monitor body (IDE 2 layout; shares helpers with `ui::serial`) |
| `plotter.rs` + `plotter_data.rs` | Serial Plotter: painter chart + pure parser/buffers |

Program UI state lives in `AppState::program_ui` (`ProgramUi`: rail tab, drawer tab, cached
example list, open sketch). Build mode: the call sites are in `App::build_body` and
`ui/toolbar.rs`.

## Testing

Headless: contrast, layout model, settings round trip, mode logic and an egui-context smoke
test that renders both modes and themes at three window sizes (`app::tests`). PNG snapshots
(`egui_kittest` + wgpu) were not added: they need a heavy GPU stack and a version matching
egui 0.29.

## Serial section (Program drawer)

- Monitor: message box + Send on top; output; bottom bar: Autoscroll, Show timestamp, Hex, line ending (No line ending / Newline / Carriage return / Both NL & CR), baud (300 to 2000000), USART (Mega), Pause, Copy all, Save log (typed path), Clear output. A baud picked differently from the sketch's shows a red `Baud rate mismatch: the sketch uses N`; output stays raw (no garbling).
- Plotter: fed per USART by `SerialLog::extend` (`PlotterData::feed`). Lines parse as `v1,v2`, `v1 v2`, tab separated, or `label:value`; unlabeled get `Value N`. Max 16 series, 2000 points each; window 100/500/1000/2000. Legend click hides a series. Pause freezes the view (window, extent, drawing, CSV export = what is visible); data keeps arriving and shows on Resume. Save log / Export CSV write via a temp file, refuse an existing file unless Overwrite is ticked. Y autoscale or manual range; x = sample or simulated time; min/max decimation per pixel column; hover crosshair; CSV export to a typed path.
## Compile / upload (Program mode)
Toolbar: Verify (check) and Upload (arrow) are disabled while compiling; a spinner and a
Cancel (x) button appear instead. The board/port box shows the selected Build board read-only
(`Pinboard virtual board (Arduino Uno|Mega 2560) - virtual port`) plus a disabled
`Virtual serial port (for Arduino IDE) - coming soon`. Toasts: green `Done compiling` /
`Done uploading`, red `Compilation error: <first error>` (`shell::push_toast_tone`).
Output drawer: live monospace lines, Copy all, Clear, progress bar after upload; setup panel
when arduino-cli or the AVR core is missing. Problems drawer: severity, message, file:line:col.
The selected drawer tab is saved in `PanelPrefs::program_drawer_tab`. Seams for the editor:
`ProgramUi::current_sketch()`, `ProgramUi::goto_line()`, `ProgramUi::diagnostics`.
