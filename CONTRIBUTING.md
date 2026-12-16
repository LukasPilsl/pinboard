# Contributing to Pinboard

Thanks for helping. Pinboard is a simulator, so most of the work is making the emulated
hardware behave like the real chip and board. Start with [README.md](README.md) for what the
app does, and [ROADMAP.md](ROADMAP.md) for what is planned.

## Licensing of contributions and sign-off

By contributing you agree that your work is licensed under the licence of the directory you
change (table below: `core/` and `tools/board-art/` MIT OR Apache-2.0, everything else
GPL-3.0-only, board art CC BY-SA 4.0). We use the
[Developer Certificate of Origin](https://developercertificate.org): sign every commit with
`git commit -s` (adds `Signed-off-by: Name <email>`). No CLA is required. CI (`dco.yml`) fails a pull request when a commit lacks a matching
`Signed-off-by:`; fix it with `git commit --amend -s` or `git rebase --signoff origin/main`.

Do not paste code from GPL projects (for example simavr) into `core/`, and do not add GPL or
LGPL dependencies to `core/`. Check new crates with `cargo deny check licenses`. Please follow
the [Code of Conduct](CODE_OF_CONDUCT.md). This section is not legal advice.

## Continuous integration

Every pull request runs the workflows in `.github/workflows/`: `ci.yml` (Rust build, test, clippy and
fmt on Linux, macOS and Windows with the minimum Rust 1.94 and current stable; `cargo deny`; gitleaks;
the UI type check and tests) and `dco.yml` (sign-off check). The firmware rebuild runs weekly or
manually and does not gate merges; the workflows above must be green before merge. See [docs/release.md](docs/release.md) for the release workflow.

## Repository layout

| Path | What lives there | License |
|------|------------------|---------|
| `core/` | `pinboard-core`: CPU, peripherals, board loading, breadboard model, DC solver. No GUI dependencies. | MIT OR Apache-2.0 |
| `engine/` | `pinboard-engine`: emulator thread, project folders, placement, arduino-cli toolchain. UI-independent. | GPL-3.0-only |
| `desktop/src-tauri/` | `pinboard-desktop`: Tauri 2 commands and events. Thin glue over `engine`. | GPL-3.0-only |
| `desktop/ui/` | Svelte 5 + TypeScript front end, Monaco editor, Playwright and vitest tests. | GPL-3.0-only |
| `discovery/` | `pinboard-discovery`: Arduino pluggable-discovery tool for virtual serial ports (prototype). | GPL-3.0-only |
| `tools/board-art/` | Generates `boards/<name>/art.json` from Arduino's design files. | MIT OR Apache-2.0 |
| `tools/avr8js-oracle/` | Node script that regenerates the avr8js golden traces used by `core` tests. | MIT (avr8js) |
| `boards/` | `board.toml` (electrical and pin data) and `art.json` (drawing) per board. | see NOTICE-art.md for art |
| `components/` | One folder per part: `component.toml` (and optional `icon.svg`). | - |
| `firmware/` | Example sketches, `build.sh`, and the committed `out/*.hex` files. | - |

Data files (`boards/`, `components/`, `firmware/`) are found relative to the repository
root in development. The desktop app reads them from the data directory it is started with.

## Build

Requirements: Rust (stable), Node.js LTS with npm. Tauri needs its
[platform prerequisites](https://v2.tauri.app/start/prerequisites/).

```sh
# Rust workspace (from the repository root)
cargo build --workspace

# Desktop UI
cd desktop/ui
npm install
npm run build        # type check (svelte-check) and production build into dist/
npm run tauri dev    # the desktop app with hot reload
```

## Test, lint and format

```sh
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --check

cd desktop/ui
npm test             # vitest: geometry, viewport, wires, serial parsing
npm run shots        # Playwright screenshots into desktop/ui/shots/ (gitignored)
```

Notes:
- The emulator tests run real firmware, and some timing tests are sensitive to load. If one
  fails once, re-run it alone (`cargo test -p pinboard-core --test <name>`) before you
  investigate. Report flaky tests in the PR.
- `npm run shots` needs Chromium once: `npx playwright install chromium`.
- The Rust tests need no Node. Node is only needed to regenerate avr8js fixtures (below).

## Testing philosophy

Pinboard is trusted only as far as its tests say the chip behaves like the real chip.

1. **Oracle tests against avr8js.** The instruction families listed in `tools/avr8js-oracle/gen.mjs`
   are checked against avr8js 0.21.1 (`core/tests/cpu_oracle.rs`), replaying golden traces in
   `core/tests/fixtures/`. The traces
   come from `tools/avr8js-oracle/gen.mjs`, which is deterministic. When avr8js and the AVR
   Instruction Set Manual disagree (for example the H flag on SUB and NEG), the manual wins, and
   the decision is recorded in ROADMAP.md. To regenerate:
   ```sh
   cd tools/avr8js-oracle && npm ci && node gen.mjs
   cd ../.. && cargo test -p pinboard-core --test cpu_oracle
   ```
   Commit fixture changes together with the generator change.
2. **Real firmware end to end.** `core/tests/e2e_firmware.rs`, `cpu_blink_hex.rs` and
   `e2e_circuit.rs` run compiled sketches from `firmware/out/` on the Uno and the Mega 2560,
   and check LED circuits on a breadboard. These are the acceptance tests for each phase. The
   ROADMAP notes that the e2e tests need `cargo test --release`; use it when you check timing.
3. **Equivalence.** `core/tests/mcu_batching.rs` checks that `Mcu::run_cycles` gives the same
   state, pin events and serial frames as single steps. Any change to peripheral ticking must keep
   it green.
4. **Mutation checks.** For changes to timers, USART, ADC or the solver, reviewers break the code
   on purpose (an off-by-one, a missing flag) and confirm that a test fails. A change that survives
   a deliberate break is not tested yet.
5. **Look at the UI.** For desktop UI changes, run `npm run shots` and open the PNGs.
   `docs/desktop-ui.md` describes the real-window self-test (`PINBOARD_SELFTEST`), which drives
   the built app and writes a report plus screenshots.
6. **Fixture drift.** The breadboard layouts (`desktop/ui/src/lib/circuit/layouts.json`) are
   generated from `core` and checked by a test. Regenerate them with
   `UPDATE_FIXTURES=1 cargo test -p pinboard-desktop fixture` in the same commit as the change
   that made them stale.

Fidelity goals (ROADMAP.md): timers and serial are cycle-accurate; other peripherals are
behavior-level until a phase needs more. Do not build GPIO, ADC, I2C or SPI detail beyond what
a phase needs.

## Licenses

- `core/` is MIT OR Apache-2.0. **Never add a GPL dependency to `core`**, directly or through a
  transitive crate. The rest of the workspace is GPL-3.0-only.
- Check the license of every new crate or npm package before you add it. Put its license in the PR
  description when it is not MIT, Apache-2.0 or BSD.
- Do not commit datasheets, Arduino design files, or other reference material. The board art
  in `boards/*/art.json` is derived from Arduino's CC BY-SA 4.0 files and is attributed in
  NOTICE-art.md. Keep that file up to date if you change the art.
- Reference emulators (avr8js, simavr) are test oracles. Do not copy their code.

## Adding data

- **Boards**: `boards/<name>/board.toml`. A value needs two independent sources before it counts
  as verified. Otherwise list its field path in `unverified`. See `docs/board-format.md`.
- **Components**: see [docs/adding-a-component.md](docs/adding-a-component.md). A new part
  variant (a different LED colour, a different resistor value) needs only a TOML file. A new
  behavior type needs code in `core`.

## Pull requests

- Branch names: `feat/…`, `fix/…`, `refactor/…`, `docs/…`, `chore/…`.
- Commit messages: a short imperative subject (`Add blue LED component`). Add a body only when the
  reason is not obvious.
- One concern per PR, reviewable in one sitting.
- The PR description says what changed, why, and how you tested it. Paste the output of
  `cargo test --workspace` (the summary lines are enough), and attach screenshots for UI changes.
- Changes that touch CPU instruction semantics, timers, USART, the bootloader protocol, serial
  ports, code signing, or the board file format need a careful review and extra tests. Say so in
  the PR.
- Before you open the PR, run the build, test, clippy and fmt commands above. Fix every warning;
  clippy runs with `-D warnings`.

## Reporting bugs

Open an issue with the board, the sketch (or a minimal one), the expected behavior, and what
the simulator did. For CPU issues, a small sketch that differs from avr8js or from a real board is
the most useful report.
