# Releasing Pinboard

Releases are **unsigned pre-releases** for now (decision D7): no signing certificates, no secrets. Users confirm
the first launch by hand (see [Unsigned builds](#unsigned-builds-what-users-see)).

## Toolchain policy

Every crate declares `rust-version = "1.94"`; CI builds and tests with 1.94 (the minimum) and with current
stable. Node.js 20 is the supported frontend toolchain. Raise `rust-version` in all five `Cargo.toml` files
(`core`, `engine`, `discovery`, `tools/board-art`, `desktop/src-tauri`) together, and the matrix in
`.github/workflows/ci.yml`.

## Build installers locally

```
cd desktop/ui && npm ci
npm run tauri:build                      # release bundles for the host OS and architecture
npm run tauri:build -- --bundles dmg     # one format
npm run tauri:build -- --debug           # faster, unoptimised
```

Output: `target/<profile>/bundle/` (workspace `target/` at the repository root; with `--target <triple>` it is
`target/<triple>/<profile>/bundle/`). Name and version come from `desktop/src-tauri/tauri.conf.json` and the crate
version. Keep `desktop/ui/package.json` `version` in step with them: the About dialog shows it
(`__APP_VERSION__`, defined in `desktop/ui/vite.config.ts`).

| OS | Bundles |
|----|---------|
| macOS | `.app`, `.dmg` (arm64, x86_64, universal) |
| Windows | NSIS `-setup.exe` |
| Linux | `.deb`, `.AppImage` (x86_64, aarch64) |

Tauri can only build the bundles for the OS it runs on. The `.dmg` step drives Finder through AppleScript; it
needs a logged-in desktop session (it times out in a headless one: the `.app` still builds).

### What the bundle contains

`bundle.resources` in `tauri.conf.json` lists only what the app reads at run time. At start the app points
`PINBOARD_DATA_DIR` at the resource directory (`desktop/src-tauri/src/lib.rs`) when it contains `boards/`:

- `boards/`, `components/`: board and component data (read from disk by the engine).
- `firmware/out/{blink_classic,adc_read,millis_pwm,serial_hello}_{uno,mega2560}.hex`: the Templates menu loads
  these (`template_cmds.rs`). The other fixtures in `firmware/out` are tests only and are not bundled. See
  `firmware/README.md` for the LGPL notes.
- `licenses/`: `LICENSE`, `LICENSE-MIT`, `LICENSE-APACHE`, `NOTICE`, `NOTICE-art.md`, `THIRD_PARTY_LICENSES.md`,
  `LGPL-2.1.txt` and `avr-libc-LICENSE.txt` (for the bundled firmware images; `firmware/README.md` is bundled too)
  (GPL compliance: the texts travel with the binary). The same texts, plus Monaco's `ThirdPartyNotices.txt`, are
  compiled into the UI and shown by About > Licences.
- Dev note: `tauri dev` points `PINBOARD_DATA_DIR` at the resource copy tauri-build places in the cargo target
  dir (`target/debug`), so edits to `boards/` or `components/` need a rebuild to show up (or set
  `PINBOARD_DATA_DIR` to the repo root). Without the app's `setup`, `data_dir()` (`engine/src/state.rs`)
  skips directories whose own or two parent directories hold cargo's `CACHEDIR.TAG` and falls back to the
  repository root.
- Sidecars `pinboard-discovery` and `pinboard-monitor` (`bundle.externalBin`).
- `.deb` only: MIME type, Debian copyright and licence files under `/usr/share/doc/pinboard/`
  (`packaging/linux/`).

### Sidecars and target triples (`desktop/src-tauri/build.rs`)

Tauri expects `binaries/<name>-<target triple>`. `build.rs` builds both sidecars with a nested cargo (own target
dir) for the triple cargo is compiling for (`TARGET`: the host triple for a plain build, the `--target` value
otherwise; Tauri also exports it as `TAURI_ENV_TARGET_TRIPLE`) and stages them in `desktop/src-tauri/binaries/`
(ignored by git).

**Universal macOS (opt-in).** `tauri build --target universal-apple-darwin` compiles the app once per
architecture and then looks for `<sidecar>-universal-apple-darwin`. Cargo's build scripts are not told that it is a
universal build, so it is opt-in:

```
rustup target add aarch64-apple-darwin x86_64-apple-darwin
PINBOARD_UNIVERSAL=1 npm run tauri:build -- --target universal-apple-darwin --bundles dmg
```

With `PINBOARD_UNIVERSAL=1` (or `TAURI_ENV_TARGET_TRIPLE=universal-apple-darwin`) `build.rs` builds both
slices, stages each per-architecture binary, and `lipo -create`s the universal one. Without the variable the
host flow is unchanged.

## CI (`.github/workflows/ci.yml`)

Triggers: push to `main`, pull requests, manual run, weekly schedule (the schedule only runs the firmware job).

- `rust`: ubuntu-22.04, macos-15, windows-latest x Rust stable and 1.94. `cargo fmt --check`,
  `cargo clippy --workspace --all-targets -- -D warnings`, tests through `scripts/ci-test.sh`. Two real-time
  tests are known timing flakes on loaded runners (`millis_pwm_reports_duty_and_dims_led`,
  `max_speed_toggles_d13`): if they are the only failures they are re-run once; anything else fails.
- `deny`: `cargo deny check` (`deny.toml`) and the strict `core` check (`deny-core.toml`: no copyleft in `core`).
- `gitleaks`: secret scan over the full history.
- `ui`: vitest, build, Playwright (chromium, browser cache) on Linux only.
- `firmware`: manual or weekly rebuild of `firmware/out` with `scripts/build-firmware.sh`, uploaded as an artifact.

`.github/workflows/dco.yml` (pull requests) requires a `Signed-off-by:` trailer that matches the author on every
commit, see CONTRIBUTING.md. All of these are inert until the repository has a GitHub remote.

## Release workflow (`.github/workflows/release.yml`)

Push a tag `vX.Y.Z` (the tag must match the version in `tauri.conf.json`/`package.json`). The workflow builds:
macOS arm64, macOS x86_64 and macOS universal (all on `macos-15`), Windows x86_64 (NSIS, native), Linux x86_64
(`.deb` + `.AppImage`, ubuntu-22.04) and Linux aarch64 (`ubuntu-22.04-arm`, a free runner for public repositories;
remove the matrix entry if the label is not available to the account). A second job with `contents: write` (the
only one) creates a **draft, pre-release** GitHub release with all installers and `SHA256SUMS`. Review the draft,
then publish it by hand. No secrets are used.

The release body comes from `.github/release-notes.md` (the install guide). The workflow replaces every `@VERSION@`
with the tag's version (`v0.1.1` gives `0.1.1`) and passes the result to `gh release create --notes-file`. Edit the
template in the repo before tagging; keep the `@VERSION@` placeholder wherever a version appears in a file name or command.

`THIRD_PARTY_LICENSES.md` is a committed file (cargo-about is not part of the pipeline). Regenerate it when the
dependency set changes.

## Unsigned builds: what users see

- **macOS (Gatekeeper):** the app is ad-hoc signed (`signingIdentity: "-"`) but not notarised, so Gatekeeper
  blocks the first launch ("cannot be opened because the developer cannot be verified"). Right-click the app,
  choose Open, then Open again; or run `xattr -dr com.apple.quarantine /Applications/Pinboard.app`.
- **Windows (SmartScreen):** "Windows protected your PC": More info, then Run anyway. Reputation builds only with
  a signed binary and download volume. WebView2 must be installed (Windows 11 has it).
- **Linux:** no signing gate. `.AppImage` needs `chmod +x`; `.deb`: `sudo apt install ./pinboard_*.deb`.

## Signing later (not enabled; ask the shareholder first)

Nothing in the repository enables signing and nothing uses secrets. The workflow carries commented placeholders.

**macOS notarisation** (Apple Developer Program, USD 99/yr): create a Developer ID Application certificate, export
it as `.p12`, and add repository secrets `APPLE_CERTIFICATE` (base64), `APPLE_CERTIFICATE_PASSWORD`,
`APPLE_SIGNING_IDENTITY`, `APPLE_ID`, `APPLE_PASSWORD` (app-specific password), `APPLE_TEAM_ID`. Uncomment the `env:`
block in the "Build installers" step; Tauri then signs and notarises. Remove or override `signingIdentity: "-"`.

**Windows:** [SignPath Foundation](https://signpath.org/) signs open-source projects for free (apply first;
needs a project, a signing policy and an API token). Submit the NSIS installer from the build job to SignPath with
their GitHub action and upload the signed file instead of the unsigned one. Alternatives: an OV/EV certificate or
Azure Trusted Signing via `bundle.windows.signCommand`.

## Virtual serial ports

Serial setup per OS (pty pairs on macOS and Linux, com0com on Windows) is in
[serial-ports-research.md](serial-ports-research.md) and [serial-ports-prototype.md](serial-ports-prototype.md).
Windows users need a virtual COM pair driver installed first.

## Licences and attribution

- `core` crate: MIT OR Apache-2.0. `engine`, `discovery` and the desktop app (Rust and UI): GPL-3.0-only. Never
  add a GPL dependency to `core`.
- Board art (`boards/*/art.json`) derives from Arduino Rev3 design files under CC BY-SA 4.0; see
  [../NOTICE-art.md](../NOTICE-art.md).
- **About-dialog requirement:** the app keeps an About dialog (logo menu, About Pinboard) with the version, the
  licence split, the non-affiliation notice for the Arduino trademark, the source link and the bundled licence
  texts (Third-party licences).
