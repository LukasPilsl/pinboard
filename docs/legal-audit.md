# Pre-publication legal, licensing and privacy audit and resolution log

> This is an engineering audit, not legal advice. It is kept in the public repository for transparency (decision D9). No lawyer has reviewed it.

## Status as of 2026-12-16

All nine decisions are recorded; D5 execution and the trademark search remain open on `main` (HEAD `e245519` at the time of writing). What is left are manual steps for the shareholder, listed below and in [publishing.md](publishing.md). The sections after "Evidence appendix" are the original findings; where they say "on this branch" or "pending" they describe the state before the commits named here, and this status section is authoritative.

### Blockers and should-fix items

| Item | Status | Resolved by (commit on `main`) | Remaining |
|------|--------|-------------------------------|-----------|
| B1 `reference/` not ignored | RESOLVED | `a974c9a` (`.gitignore`) | Keep the folder local; confirm with `git check-ignore -v reference/x` before publishing |
| B2 `core/LICENSE-APACHE` was a stub | RESOLVED | `a974c9a` | none |
| B3 no root `LICENSE` | RESOLVED | `a974c9a` | none |
| B4 Arduino marks in board art | RESOLVED | `bf4d4d1` (generator strips the strings, `tools/board-art/tests/brand_free.rs` guards it) | none |
| B5 name and trademark | PARTLY RESOLVED | `bf4d4d1` (name kept, referential tagline adopted) | OPEN: trademark register search by the shareholder (see below) |
| S1 tracked `.DS_Store` | RESOLVED | `a974c9a` | none |
| S2 commit identity (business email in metadata) | OPEN (procedure ready) | decided as D5 | Rewrite on a fresh clone at publish time: [publishing.md](publishing.md) section 2 |
| S3 firmware `.hex` and LGPL | RESOLVED | `e245519` (`scripts/build-firmware.sh`, CI job `firmware`, LGPL-2.1 and avr-libc texts in `licenses/`, hex files bundled as Tauri resources) | none |
| S4 teal colour | ACCEPTED | `bf4d4d1` (marks removed; colour kept, a colour alone is weak) | none |
| S5 About dialog and licence texts | RESOLVED | `e245519` (`AboutDialog.svelte`, `LicensesPanel.svelte`, bundle config) | none |
| S6 full licence texts for Rust crates | OPEN | `THIRD_PARTY_LICENSES.md` has the table only | Generate full texts with `cargo about` at release time |
| S7 `deny-core.toml` / cargo-deny in CI | RESOLVED | `e245519` (CI job `cargo deny`) | First green run happens on GitHub |
| S8 branch hygiene | OPEN (procedure ready) | | Publish `main` and tags only: [publishing.md](publishing.md) section 3 |
| S9 AI-authorship note | RESOLVED | `a974c9a` (README note) | none |
| N2 Dependabot, audit in CI | PARTLY | `e245519` (cargo deny and gitleaks in CI) | OPEN: enable Dependabot in the repository settings |
| N3 SPDX / `reuse lint` | OPEN | | `REUSE.toml` exists, there is no `LICENSES/` directory, so `reuse lint` is expected to report gaps; not run |
| N4 Tauri `"csp": null` | OPEN | | Set a CSP before a signed release (`desktop/src-tauri/tauri.conf.json:25`) |
| N5 crate and npm names | RESOLVED (researched) | see "Research results" | Reserve crate names after the first publish if wanted |

### Decisions

| Decision | Status | Resolved by | Result |
|----------|--------|-------------|--------|
| D1 board art branding | RESOLVED | `bf4d4d1` | Brand strings stripped; boards labelled `UNO R3` / `MEGA 2560 R3` |
| D2 product name | RESOLVED, search OPEN | `bf4d4d1` | Keep "Pinboard" with the tagline "Pinboard — a circuit simulator for Arduino boards"; register search pending |
| D3 Arduino VID/PID | RESOLVED | `393a7e4`, `39fc67b` | Opt-in setting "Identify as an Arduino Uno/Mega", default off |
| D4 firmware hex policy | RESOLVED | `e245519` | Hex files stay committed as fixtures, rebuilt in CI from the `.ino` sources, LGPL texts shipped |
| D5 history strategy | DECIDED, execution OPEN | | Publish `main` only; rewrite author and committer to the GitHub noreply address on a fresh clone |
| D6 contributions | RESOLVED | `a974c9a` (DCO text), `e245519` (`dco.yml`) | DCO sign-off, no CLA |
| D7 signing | RESOLVED for now | `e245519` (`release.yml`, `docs/release.md`) | Unsigned draft pre-releases first; signing later |
| D8 MIT holder name | RESOLVED | `bf4d4d1` | "Lukas Pilsl and the Pinboard contributors" |
| D9 keep this audit public | RESOLVED | this document | Kept as `docs/legal-audit.md` with the engineering-not-legal-advice header |

### Still OPEN (manual, not done by any agent)

1. Name trademark search by the shareholder: USPTO and EUIPO, classes 9 and 42 (steps in "Research results").
2. First manual Arduino IDE 2.x GUI run with the default (VID/PID off) path before the release: pick the board once under Tools > Board, Upload, open the Serial Monitor. Only `arduino-cli` was tested end to end (`docs/serial-ports.md`).
3. Windows and macOS code signing (SignPath Foundation for Windows, Apple Developer ID and a notarisation account for macOS). Both are shareholder decisions. Until then builds are unsigned.
4. `reuse lint` gaps: no `LICENSES/` directory, `REUSE.toml` unvalidated.
5. Full licence texts for Rust crates via `cargo about` at release time (S6).
6. GitHub repository settings (description, topics, branch protection, private vulnerability reporting, Dependabot): [publishing.md](publishing.md) section 4.
7. History rewrite and first push: [publishing.md](publishing.md) sections 2 and 3.
8. A Tauri CSP (N4).

## Research results (2026-12-16)

Evidence only; not legal advice. Sources were queried on 2026-12-16.

**GitHub and registries**
- GitHub account `LukasPilsl`: numeric id `187328582` (public, from the GitHub users API). The noreply address is `187328582+LukasPilsl@users.noreply.github.com`. The account has one other public repository (`mathcraft`), no conflict.
- Repository `lukaspilsl/pinboard`: HTTP 404, so the name is free.
- crates.io: `pinboard-core`, `pinboard-engine`, `pinboard-discovery`, `pinboard-desktop` and `board-art` are free (404). The bare name `pinboard` is taken (a lock-free data publishing crate, 132k downloads). We do not need it.
- npm: `pinboard` is taken (a pinboard.in API client). `pinboard-ui` is free. The scope `@lukaspilsl` could not be verified.

**Trademark evidence** (search-engine and web-page checks only; the trademark databases are JavaScript apps and were not queryable)
- pinboard.in (social bookmarking, launched 2009): no registered PINBOARD mark was found. One aggregator lists a Class 38 mark for its owner; the mark text is unconfirmed.
- PINGBOARD: US Reg. 4920367, Pingboard, Inc. (org-chart software, a neighbour of classes 9 and 42). Different spelling.
- Other uses of the word: a Mac App Store notes app "Pinboard" and "Pinboard for Pinterest".
- GitHub repositories named `pinboard` (top results by stars) are API clients and monitoring tools; none is an electronics or simulator project.
- Not checked: Microsoft Store, Flathub, Snap, Homebrew.
- Manual steps for the shareholder: search PINBOARD, "PIN BOARD", PINBOARDS and PINGBOARD in classes 9, 42, 41 and 45 at tmsearch.uspto.gov, TMview (tmdn.org/tmview), the WIPO Global Brand Database (branddb.wipo.int) and the EUIPO eSearch (euipo.europa.eu/eSearch). Note status (live or dead), owner and goods.

**Arduino trademark policy** (https://www.arduino.cc/en/trademark, "Last revision November 25, 2020", read 2026-12-16)
- "the Arduino trademark should follow a referential phrase such as 'compatible with', 'for' or 'with'."
- Use "In the name of a third-party product": not allowed.
- Nominative use ("when referring to or describing an Arduino product") is allowed.
- Adopted wording: "Pinboard — a circuit simulator for Arduino boards" ("for" is a referential phrase). The Arduino logo is not used and "arduino" is not in the name. The page has no clause on repository names.

**Pluggable discovery and licences**
- `arduino-cli` is GPL-3.0 (Arduino also offers a commercial licence). The discovery and monitor protocols are documented specifications; implementing them as an independent program does not copy GPL code. Do not copy `arduino-cli` code into the MIT/Apache crates. The licence of the specification pages was not confirmed.

## Evidence appendix: original findings

The text below is the original audit, kept as evidence. Counts and "this branch" statements are snapshots from the time of writing.

Date: 2026-12-16. Scope: the whole repository before publishing at github.com/lukaspilsl. Counts are snapshots, not live numbers: as of main d2d23a7: 129 commits on main; `git rev-list --all --count` = 341 at that time (the number grows as workers add branches: it is only a snapshot); local branches: 316 (168 `worktree-agent-*`) as of 2026-12-16.
**This is an engineering review, not legal advice.** Where counsel is worth paying for it says so.
Generated legal texts (commit a974c9a: LICENSE files, CODE_OF_CONDUCT, NOTICE, deny.toml, REUSE.toml) are standard texts or drafts, also not legal advice.

Status tags used below: **verified** = re-checked in the final pass with the command or file named; **unverified** = taken from the first pass or from general knowledge and not re-checked here.

## Audit method and limits

- Engineering review only. No lawyer has reviewed this. Nothing here is a legal opinion.
- No trademark register was searched (no USPTO, EUIPO or other register). The "Pinboard" note in section 4 comes from a search-engine query in the first pass only.
- crates.io: only `pinboard-core` was checked (404 in the first pass, not re-run). No other crate names, no npm names.
- Licence tallies, re-run in the final pass: (1) `Cargo.lock` packages matched against the declared `license` field in the local cargo registry cache (446 registry packages found, 5 workspace crates); (2) `cargo tree --offline -p pinboard-core` for core's dependency tree; (3) `npx license-checker@25 --production` on `desktop/ui` (using the node_modules in the main checkout). **Not run in the final pass:** `cargo-license` and `cargo-deny` (not installed; the first pass's `cargo-deny` result is unverified here), `reuse lint`, `cargo-about`.
- Secrets: gitleaks 8.30.1 (brew). `gitleaks dir` on the working tree, and on an export of all history (`git log --all -p --text`, 14.3 MB, all refs) written to a scratch file. `gitleaks git` mode was refused in the review sandbox, so the history scan is a patch scan (added lines, binary content as text), not a blob scan.
- Items tagged unverified (external prices, Apple/Windows signing terms, the Arduino trademark page quotes, CC BY-SA compatibility, USB-IF policy) need a re-check before anyone relies on them.

## Tools run

- gitleaks 8.30.1: working tree (4.68 MB) and all-refs history export (14.3 MB): **no leaks**.
- License tallies: see method above. Counts in section 2 are from these runs.
- Not run: `reuse lint` (not installed; REUSE.toml is an unvalidated draft), cargo-about (not installed), cargo-deny (not installed in the final pass).

## 1. Findings by severity

### BLOCKERS (fix before pushing)

| # | Finding | Evidence | Fix |
|---|---------|----------|-----|
| B1 | `reference/` (95 MB, verified with `du -sh`: third-party datasheets/PDFs, Arduino design zips, `emulators/` (avr8js, simavr), `protocols/`) is **untracked and was not gitignored on main**; one `git add -A` publishes it. | Verified: `git show main:.gitignore` has no `reference` entry; `du -sh reference` = 95M. Zip references in `NOTICE-art.md:18-19`. avrdude/optiboot contents: unverified. | Done in `a974c9a`: `reference/` added to `.gitignore`. Keep the folder local; `reference/arduino/*/SOURCES.md` lists origins. |
| B2 | `core/LICENSE-APACHE` was a 683-byte stub, not the licence text. | Verified: `git cat-file -s main:core/LICENSE-APACHE` = 683; `a974c9a` = 11358. | Done in `a974c9a`: official Apache-2.0 text; root copies added. |
| B3 | No root `LICENSE` on main; GitHub would show "no licence". | Verified: `LICENSE`, `LICENSE-MIT`, `LICENSE-APACHE`, `NOTICE` are added by commit 919d9d9 (`git show --stat`). | Done in `a974c9a`. |
| B4 | Board art carries Arduino brand text (listed in full below). The first draft also said the Mega might carry logo polygons: **checked, it does not**. | Verified: silkscreen layers hold only lines and one arc each (no polygons) in both `art.json` files; the rendered preview (`tools/board-art/preview/*.svg`) shows wordmark text only, no infinity logo. | Strip the brand strings in `tools/board-art` (`src/lib.rs`, see list) and regenerate; rename the boards `UNO R3` / `MEGA 2560 R3`. Decision D1. The CC BY-SA licence on the design files does not license the trademark. Done in `bf4d4d1`. |
| B5 | Name and trademark decision (Pinboard) not made; see section 4. Renaming after publication is far more painful. | | Decision D2; adopted in `bf4d4d1`, register search still open. |

**B4 full list of brand-related strings in the board art (verified):**

| Where | String | On canvas? |
|-------|--------|-----------|
| `boards/uno/art.json` line 1, `labels[4]` (x 40.64, y 15.24) | `Arduino` | Yes: `KEEP` set (`desktop/ui/src/lib/components/canvas/artStyle.ts:117-133`, entry `ARDUINO`) |
| `boards/uno/art.json` line 1, `labels[12]` (y 19.05) | `UNO` | Yes (`UNO` in `KEEP`) |
| `boards/uno/art.json` line 1, `labels[15]` (x 56.515) | `TM` | No (not in `KEEP`); in data and preview |
| `boards/uno/art.json` line 1, `labels[44]` (x 32.512) | `www.arduino.cc` | Yes (`WWW.ARDUINO.CC` in `KEEP`) |
| `boards/mega2560/art.json` line 1, `labels[5]` (x 50.165, y 39.357) | `Arduino` | Yes (`ARDUINO`) |
| `boards/mega2560/art.json` line 1, `labels[94]` (y 43.167) | `MEGA 2560` | Yes (`MEGA 2560`) |
| `boards/mega2560/art.json` line 1, `labels[46]` (x 61.468) | `Arduino.org` | Yes (`ARDUINO.ORG`) |
| `boards/mega2560/art.json` line 1, `labels[93]` (x 66.421) | `TM` | No |
| `boards/mega2560/art.json` line 1, `labels[51]`, `[52]` | `MADE IN`, `ITALY` (origin marking; a fact, not a mark: keep or drop, your call) | Yes (`MADE IN`, `ITALY` in `KEEP`) |
| `boards/uno/art.json` and `boards/mega2560/art.json` line 1, top-level `name` | `ARDUINO UNO`, `ARDUINO MEGA 2560` | No: no code reads `art.name` in `desktop/ui` or `core/src` (verified with grep); data only |
| `tools/board-art/src/lib.rs:280-281` | the generator's names `"ARDUINO UNO"`, `"ARDUINO MEGA 2560"` | generator input |
| `tools/board-art/preview/uno.svg` lines 272 (`Arduino`), 280 (`UNO`), 283 (`TM`), 312 (`www.arduino.cc`) | same strings | preview only |
| `tools/board-art/preview/mega2560.svg` lines 355 (`Arduino`), 396 (`Arduino.org`), 401-402 (`MADE IN`, `ITALY`), 443 (`TM`), 444 (`MEGA 2560`) | same strings | preview only |

Not brand strings, checked and left alone: `desktop/ui/src/lib/api.ts:19-20` and `StartScreen.svelte:16` show "Arduino Uno" / "Arduino Mega 2560" as board names in the UI (nominative use, see section 4). `core/src/art.rs:143` and `NOTICE-art.md` are attribution.

**D1 colour note:** the board body teal (real-board colour) is left as is. The `#00979D` family is also Arduino's brand teal, and the UI accent is `#00757b`/`#35b8bd` with logo teal `#00979D`. Decision: keep. A colour alone is not protectable; only the combination with the Arduino logo or wordmark would be, and both are now gone from the art.

**Note on the on-canvas subset:** `BoardArt.svelte:44` draws only labels that pass `keepLabel`, and it also hides labels near LEDs (`nearLed`, not checked). The data and the previews still carry `TM`, so removing the strings in the generator is the complete fix.

### SHOULD fix

- S1. `.DS_Store` was tracked (`core/.DS_Store`): removed from the index, `.DS_Store` added to `.gitignore`. (Verified: stat shows the deletion.)
- S2. Commit identity (verified with `git log --all --format` author/committer count): 341 commits across all refs at the snapshot (see line 3). 340 are `Pinboard` with the shareholder's business email address (author and committer); 1 is `review <review@local>` (commit 6e84463, not on main). All 129 main commits are `Pinboard`. The business email will be public for every commit. Decide: keep, or rewrite to a GitHub noreply address (`<id>+lukaspilsl@users.noreply.github.com`). Rewriting history before first publication is harmless (no one has clones) but needs your OK (CLAUDE.md section 8). Also set `git config user.email` to the noreply before further commits and turn on "Block command line pushes that expose my email" in GitHub settings.
- S3. (Resolved in `e245519`: CI rebuilds the hex files, the LGPL-2.1 and avr-libc texts are in `licenses/`, and the hex files are now bundled as Tauri resources, so the statements below about "not bundled" describe the earlier state.) Firmware `.hex` files: 12 tracked in `firmware/out/` (verified: `git ls-files firmware/out`). Provenance verified in `firmware/README.md:26-27` (arduino:avr core 1.8.6, avr-gcc 7.3.0-atmel3.6.1-arduino7). That the hex files contain the LGPL-2.1+ Arduino core and avr-libc is **unverified** (expected for any Arduino build; not inspected). They are read by `core/tests` with `include_str!` (verified, `firmware/README.md:8`). The app's Examples menu reading them: unverified. See section 3 for the options.
- S4. (Accepted: the colour is kept, the Arduino marks are gone.) Teal `#00979D` (verified: `assets/logo/README.md:3`, palette line). It is Arduino's brand teal per the first pass (**unverified**). A colour alone is weak trademark material, but it adds to the "looks like Arduino" impression together with B4. Consider a different primary colour (cosmetic, your choice).
- S5. RESOLVED in `e245519`: `desktop/ui/src/lib/components/AboutDialog.svelte` (with `LicensesPanel.svelte`) is on main. Original text: the About dialog existed only on a release branch. Installer must also ship `LICENSE`, `THIRD_PARTY_LICENSES.md`, Monaco `ThirdPartyNotices.txt` and the OFL text for Inter (GPL: licence text must accompany binaries; OFL: notice with the font).
- S6. `THIRD_PARTY_LICENSES.md` lists Rust crates in a table without full texts (**unverified** beyond the file's existence). MIT/Apache/BSD require the copyright notices; generate full texts with `cargo about` at release time.
- S7. "core has no GPL dependency" must stay true. The tree check now passes on the verified dependency list (section 2). `deny-core.toml` is the intended CI check; its result is **unverified** in the final pass (cargo-deny not run). Add it to CI.
- S8. Branch hygiene (verified, snapshot as of 2026-12-16): **316 local branches** (see line 3), 0 remotes, 0 tags; of these **168 are `worktree-agent-*`** (first draft said ~312 and 158). Push only `main` and tags. `git push origin main` (never `--all` / `--mirror`). Contents of the other branches were scanned by gitleaks (clean) but not reviewed for scratch artifacts.
- S9. No AI-authorship note existed. Verified with `git log main --grep`: 125 of 129 `main` commits carry `Co-Authored-By: Claude ...` (33 Haiku 5.5, 92 Sonnet 5.5). README now has an AI-assistance note (section 8). US Copyright Office guidance (2023/2025): material generated by AI without sufficient human authorship is not copyrightable; human selection, arrangement and edits are (**unverified**: not re-read). Practical effect: MIT/GPL grants still work for the human-authored parts, but enforceability of the copyleft over purely machine-written files is uncertain. Ask counsel if this matters to you; it does not block publishing.

### Nice to have

- N1. `docs/` (with `serial-ports-research.md`) quote third-party docs? Not checked line by line; spot-check before publishing.
- N2. Enable Dependabot, `cargo deny` and `cargo audit` in CI (free for public repos). `npm audit` advisories: **unverified** (first pass; not re-run).
- N3. SPDX headers per file (REUSE). `REUSE.toml` is a draft covering the tree by path; `reuse lint` not run.
- N4. Tauri `"csp": null` (verified: `desktop/src-tauri/tauri.conf.json:24`): not a legal issue, but set a CSP before release (security).
- N5. Reserve `pinboard-*` crate names early. `pinboard-core` 404 on crates.io: **unverified** in the final pass. Other names and npm names not checked.

## 2. Licence matrix

| Component | Declared | Verified | Notes |
|-----------|----------|----------|-------|
| `core/` pinboard-core | MIT OR Apache-2.0 | **yes** | `cargo tree --offline -p pinboard-core -e normal,build`: 20 dependencies, all MIT, Apache-2.0, `MIT OR Apache-2.0`, `Unlicense OR MIT` (memchr), `(MIT OR Apache-2.0) AND Unicode-3.0` (unicode-ident). **No GPL/LGPL/MPL in core's tree.** `cargo deny ... check licenses` (deny-core.toml): **unverified** in the final pass. |
| `tools/board-art` | MIT OR Apache-2.0 | yes (Cargo.toml metadata) | Depends on core only; output (art.json) is CC BY-SA 4.0 data. |
| `engine/` | GPL-3.0-only | yes (Cargo.toml metadata) | Depends on core (permissive, OK inside GPL). |
| `discovery/` + `pinboard-monitor` | GPL-3.0-only | yes | Two binaries; same crate. Bundled as Tauri sidecars (`tauri.conf.json:30`, verified): separate programs, also GPL. |
| `desktop/src-tauri`, `desktop/ui` | GPL-3.0-only | yes (`package.json:5`, `Cargo.toml`) | Links the above. GPLv3 compatible with Apache-2.0 and MPL-2.0 dependencies. |
| Full Rust tree (`Cargo.lock`, 451 packages) | | **yes** | 446 registry packages, all with declared licence metadata in the local cargo cache; 5 workspace crates. Most common: MIT OR Apache-2.0 (199), MIT (106), Apache-2.0 OR MIT (37), Zlib OR Apache-2.0 OR MIT (20), Unicode-3.0 (18), Unlicense OR MIT (14), plus variants. |
| MPL-2.0 crates | | yes | In the macOS build tree: cssparser, cssparser-macros, dtoa-short, option-ext, selectors. File-level copyleft; unmodified use is fine, source is on crates.io. |
| `MIT OR Apache-2.0 OR LGPL-2.1-or-later` | r-efi 5.3.0 and 6.0.0 (Windows/UEFI targets only, not in the macOS tree) | yes | Choose MIT or Apache-2.0; no LGPL obligation. |
| Other SPDX ids | | yes | 0BSD, BSD-3-Clause, Zlib, ISC, Unicode-3.0, Apache-2.0 WITH LLVM-exception, CC0-1.0/MIT-0 (in OR expressions), `Unlicense/MIT`. All permissive; obligation: keep notices. |
| Tauri 2, tao, wry etc. | Apache-2.0 OR MIT | yes (cargo metadata) | Uses system WebView2 / WKWebView / WebKitGTK: not redistributed by us. The Windows installer fetching the WebView2 bootstrapper from Microsoft: **unverified** (not re-read). |
| npm production (`desktop/ui`, `license-checker@25`) | | **yes** | 29 dependencies + the app: MIT 22; Apache-2.0 2 (aria-query, axobject-query); ISC 1 (lucide); BSD-3-Clause 1 (smol-toml); `Apache-2.0 OR MIT` 1 (@tauri-apps/api 2.12.5); `(MPL-2.0 OR Apache-2.0)` 1 (dompurify 3.4.17); OFL-1.1 1 (Inter). The checker labels the app `pinboard-ui` as UNLICENSED; `desktop/ui/package.json:5` says GPL-3.0-only (checker artefact, not a problem). Monaco version/licence: **unverified** beyond "MIT" in the first pass. |
| Inter font | OFL-1.1 | yes (checker) | Bundled via `@fontsource-variable/inter`; OFL: include copyright + licence text with the app (`THIRD_PARTY_LICENSES.md`; also ship in the installer), do not sell the font alone. Import location in `desktop/ui/src/main.ts`: unverified. |
| JetBrains Mono | OFL-1.1 | unverified | Only outlined paths in logo SVGs; `assets/logo/OFL-JetBrainsMono.txt` present. Not re-checked. |
| Board art | CC BY-SA 4.0 (Arduino) | yes (`NOTICE-art.md`, `source` fields) | GPLv3 compatibility of CC BY-SA 4.0 (one-way, as listed by Creative Commons): **unverified**. Keep the art files separately identified. |
| arduino-cli | GPL-3.0 | unverified | Run as an external program, not bundled (README says so). Do not bundle without GPL compliance. |
| Test oracles | avr8js 0.21.1 (`tools/avr8js-oracle/package.json:11`, verified; MIT: unverified), simavr (GPL-3), avrdude (GPL-2+) | | Read-only references in `reference/` (not published). `tools/avr8js-oracle/gen.mjs` uses avr8js as an npm dependency to produce golden JSON traces (keep the notice; add avr8js MIT notice to THIRD_PARTY if the traces are considered derived data: low risk). No code copied: `grep -ri "ported from|based on|simavr" core/src` returns nothing (verified). |

## 3. Third-party assets provenance

- **Board art** (`boards/*/art.json`): generated from Arduino's official Eagle `.brd` files (CC BY-SA 4.0; licence in the CAD zips per `NOTICE-art.md`). Attribution is in NOTICE-art.md and in each file's `source` field. Compliant on copyright; the trademark text issue (B4) is separate. Datasheet drawings were not used (only facts: pin maps, dimensions; unverified).
- **`reference/`**: all third-party, never publish (B1). Contents: Microchip/Atmel datasheets and instruction set manual (copyrighted), Arduino datasheets/pinouts/schematics, avr8js (MIT), simavr (GPL-3), avrdude (GPL-2+), optiboot (GPL-2+) (top-level folders verified; per-file licences unverified). Only facts (register addresses, pin maps, timings) are carried into `boards/*/board.toml`, `components/*/component.toml` and `core/`. Facts are not copyrightable; `description` strings in component.toml should be paraphrased (spot check in the first pass; not re-checked).
- **Firmware** (`firmware/*.ino`): `blink.ino` has a Pinboard header; `blink_classic` is the standard Arduino Blink idea (trivial); `serial_echo`, `serial_hello`, `millis_pwm`, `adc_read` appear original and trivial (unverified beyond the first pass). Add an SPDX line to each. **`firmware/out/*.hex`** (12 files, committed; built with arduino:avr 1.8.6 and avr-gcc 7.3.0 per `firmware/README.md:26-27`) probably embed the LGPL-2.1+ Arduino core and avr-libc (**unverified**, not inspected). At the time of this audit they were not in `tauri.conf.json` (no `resources` key; only `externalBin` for the two sidecars). **Now false:** since `e245519` the config lists the example hex files as `resources`, so the installer ships them (with the LGPL texts in `licenses/`). Options, cheapest first: (a) keep and add the NOTICE entry with source pointer and the LGPL text in THIRD_PARTY; the Arduino core source is public and the hex files are reproducible with `firmware/build.sh` (a reasonable good-faith source offer); (b) build hex files in CI from the `.ino` sources instead of committing them (best: no binaries in git); (c) replace with hand-written assembly fixtures for tests. If the installer ships the hex files, also include the LGPL-2.1 text and a written source offer. Counsel is wise if you sell or bundle commercially.
- **Logo/icon**: own work (layers mark + outlined wordmark; JetBrains Mono OFL). The icon placeholder on the release branch is own work (unverified). A "layers" mark is generic; low resemblance risk.
- **Templates/sketches shipped in the app**: Blink uses `firmware/out/blink_classic_*.hex` (see above; use unverified).

## 4. Trademarks and names

### Arduino

Quotes below are from the Arduino trademark page as read in the first pass (https://www.arduino.cc/en/trademark, 2026-12-16). **Unverified in the final pass** (not re-fetched).

- Allowed: using the word "Arduino" to refer to or describe an Arduino product; saying a product is "compatible with" or "for" Arduino, with the name after a referential phrase; selling derivative software.
- Not allowed: using Arduino trademarks in a third-party product's name, company name or logo, or on a product; confusingly similar names/logos; registering marks containing "Arduino"; the Arduino logo to identify non-official publications or community content. Every use should carry an acknowledgement such as "Arduino(R) is a trademark of Arduino S.r.l." Contact Arduino for unclear cases.
- Verdicts (based on the quotes above; not re-verified): (1) Names "Arduino Uno" / "Arduino Mega 2560" in the UI and docs as nominative references: **OK**, with the disclaimer. The disclaimer is already on main (README.md:131-132, NOTICE-art.md:38); also put it in the About dialog and the website. (2) Product name "Pinboard": **OK** (does not contain Arduino). Tagline "Open-source simulator for Arduino-compatible boards" is referential: OK; avoid "Arduino Simulator" as the title. (3) The board art drawing the "Arduino" word, `TM`, `www.arduino.cc` and `Arduino.org` (list in B4): **risky/avoid** (reads as official branding; not "referential"). Remove those strings and label boards "UNO R3" / "MEGA 2560 R3". There is no logo on the board silkscreen layers 21/25 (the Eagle .brd references a bitmap name a4_bn_logo2.bmp on layer 214, which is not rendered). (4) Sketchbook platform named `pinboard`: fine.
- **RESOLVED (D3, `393a7e4` and `39fc67b`): the IDs are now opt-in, default off** (setting `identify_as_arduino`, "Identify as an Arduino Uno/Mega" in the IDE connection panel; see `docs/serial-ports.md`). The text below is the pre-change analysis; its statements about the default, the line numbers and "in the code on main" describe the state before those commits.
- **USB VID/PID 0x2341 (Arduino SA's USB-IF vendor ID; general knowledge, unverified) with PID 0x0043 (Uno) and 0x0042 (Mega 2560).** At the time of the audit this was **in the code on main as the default**.
  - Shareholder decision: `ROADMAP.md:145` (2026-11-23): the virtual port MAY advertise these IDs so the IDE auto-detects the board; "revisit before public release". `docs/serial-ports-research.md:66` had recommended not claiming 2341.
  - Where, from `git grep -n -iE '0x2341|2341|0x0043|0x0042|0043|0042'` over the whole tree (verified):
    - `discovery/src/state.rs:34` (`vid()` returns `"0x2341"`); `:38` (Uno pid `0x0043`); `:39` (Mega pid `0x0042`); tests `:261-262`.
    - `discovery/src/protocol.rs:115-116` writes `vid`/`pid` into the `add` message for every port, from `Board::vid()`/`pid()`; tests at `:216-217` and `:220`.
    - `desktop/src-tauri/src/serial_ports.rs:953-954` (board/pid/FQBN table of the arduino-cli test); `:1029` (asserts vid `0x2341`); `:1030` and `:1040` (pid assert and log).
    - Docs: `docs/serial-ports.md:28` and `:31`; `docs/serial-ports-prototype.md:11`, `:16`, `:30`; `docs/serial-ports-research.md:62`, `:65`, `:66`, `:86`; `ROADMAP.md:145`.
    - Comment that goes false under default-off: `discovery/platform/boards.txt:2` (placeholder board; the comment says real boards are matched by the advertised VID/PID).
  - What it is for: the Arduino IDE 2.x (through arduino-cli) matches a detected port to a board by vid/pid, using the `upload_port` vid/pid entries of the arduino:avr core's boards.txt (cited from `docs/serial-ports-research.md:62`; not re-read from the core). With the IDs, arduino-cli lists the port with `matching_boards` = `arduino:avr:uno` (or mega) and the IDE names and auto-selects the board. Evidence: `docs/serial-ports.md`, Verified section (arduino-cli 1.2.0 and arduino:avr 1.8.8 in scratch dirs; the IDE GUI was not tested).
  - **What removing the IDs changes for users** (by reading the code; not tested in the GUI):
    - Discovery still lists the port (protocol `pinboard`, label, address). Nothing auto-matches: the IDE shows an unnamed port, and the user picks Tools > Board > Arduino Uno or Arduino Mega 2560 once per sketch (the IDE remembers the choice per sketch).
    - Upload: the existing upload test passes the FQBN explicitly (`arduino-cli upload -b arduino:avr:uno --protocol pinboard`; `docs/serial-ports.md` Verified section; `serial_ports.rs:1107-1113`), and the IDE also sends the selected board's FQBN. So upload should not depend on the IDs. **Unverified** without the IDs and without the GUI.
    - Correction to the first draft: there is no `pinboard:avr:uno` board. The installed platform's `boards.txt` is a placeholder (`discovery/platform/boards.txt:3`); uploads use `arduino:avr:uno` / `arduino:avr:mega` from the Arduino AVR core.
  - Risk assessment: a USB-IF vendor ID is assigned to a company for its real USB products. This port never reaches a USB bus, so the practical exposure is low. The concern is using another company's identifier to claim device identity. It is not a trademark use as such (the trademark rules above cover names and logos), so this is an identity and policy question, not a clear infringement. Arduino could object, and a published default is hard to walk back. Low practical risk, but not ours to assert by default.
  - Options:
    - (a) Keep as the default and document it as a "compatibility identifier" in README and NOTICE with a non-affiliation disclaimer. Pro: zero-click auto-select, already tested with arduino-cli. Con: asserts another vendor's identity in every build; Arduino may object.
    - (b) Opt-in setting, default OFF: "Identify as Arduino Uno/Mega (needed for the Arduino IDE to auto-select the board)". Pro: the tested auto-select path stays available; the default build asserts nothing about Arduino's ID. Con: a small code change (discovery flag, desktop setting, copy); the default path needs one GUI check.
    - (c) Drop the IDs; the user picks the board manually in the IDE. Pro: no identity claim at all, matching `docs/serial-ports-research.md:66`. Con: one extra step per sketch; the default GUI path is the one `docs/serial-ports.md` lists as not verified.
  - **Recommendation: (b), default OFF.** It keeps the only zero-click path we have tested, makes no vendor-identity claim in the default build, and fits the shareholder's 2026-11-23 "MAY" as opt-in. Before first release: run the default (off) path once in the real Arduino IDE 2.x (pick the board manually, Upload, Serial Monitor). If that fails, fall back to (a) with the disclaimer, or ask Arduino for written permission (as `docs/serial-ports-research.md` suggests). Decision D3 is the shareholder's.
  - (Pre-change note, superseded by D3 above.)
  - Impact of option (b), default OFF (places that go false or need updating): `discovery/platform/boards.txt:2` (comment); tests at `discovery/src/protocol.rs:216-217` (assert vid/pid in the default listing) and `desktop/src-tauri/src/serial_ports.rs:1029-1030` (assert vid/pid); `docs/serial-ports.md:28` and `:31` (describe the listing as Uno/Mega with IDs).

### "Pinboard"

- pinboard.in (Maciej Ceglowski) is a well-known social bookmarking service; "pinboard" is also a generic word (corkboard) and Pinterest-style usage. A search-engine query in the first pass found no record of a PINBOARD mark for pinboard.in (inconclusive: search engine only, not a register search; **not re-run**). Closest hit: PINGBOARD (Pingboard, Inc., classes 9/42), a different spelling. **Check yourself** at https://tmsearch.uspto.gov and https://euipo.europa.eu/eSearch for "PINBOARD" in classes 9 and 42 before you invest in a brand.
- Different field (electronics simulator vs bookmarking), so confusion risk looks low, but search-engine collision is certain. Recommendation: keep the name for the repository and use the adopted tagline "Pinboard — a circuit simulator for Arduino boards" everywhere (GitHub description, README subtitle). The "for" makes the Arduino reference referential, which is the form Arduino's policy asks for (the mark follows a referential phrase). Renaming is cheap now, expensive later: it is decision D2. (Superseded: the repository name and crate names were checked, see "Research results" at the top.)
- Counsel: only if you plan a registered mark or commercial distribution.

## 5. Privacy and secrets

- **Secrets (verified):** gitleaks `dir` on the working tree: no leaks (4.68 MB). gitleaks `dir` on an export of all history (`git log --all -p --text`, 14.3 MB, every ref): no leaks.
- **Personal paths (verified):** the history export contains the owner's home-directory path once, in the first draft of this audit (commit 919d9d9; removed from this text, path not repeated here). The only other absolute paths are fake test fixtures: `/Users/demo/Pinboard` (13 hits, e.g. `desktop/ui/tests/*.spec.ts`, `desktop/ui/src/lib/api.ts`).
- **Email (verified, correcting the first draft):** the shareholder's business email address (visible in every commit's metadata) appears in the author and committer metadata of the commits (see S2). See S2.
- Blobs: `Cargo.lock` is 116 kB (verified, `git cat-file -s HEAD:Cargo.lock`). Test fixtures "130 kB": unverified. No `.env`, keys, or dmg/exe/zip/pdf blobs: the gitleaks scan covers keys (verified); binary blob types: unverified. Repo size: 17.97 MiB packed (verified, `git count-objects -vH`).
- Network code (verified, `git grep -E 'reqwest|ureq|updater|fetch\(|https?://'` in `desktop/src-tauri/src`, `engine/src`, `core/src`, `discovery/src`): no matches. The dev URL `http://localhost:1420` in `tauri.conf.json`: from the first pass, not re-grepped. No privacy policy needed today; state "no data collected" in the README. **Update:** the UI now has an update checker, the app's only network request: one GET to `https://api.github.com/repos/LukasPilsl/pinboard/releases` (5 s timeout, no auth, no custom identifying data; GitHub sees the user's IP and the webview's default User-Agent, as for any request), once per launch, toggleable (default on) in About, plus a manual button. The app does not download or install anything; the pill opens the release page in the system browser (only `github.com/LukasPilsl/pinboard` URLs). Revisit this section if an auto-updater is added. arduino-cli, run by the user, may download cores on its own terms.
- Co-Authored-By trailers (snapshot as of main d2d23a7): 125 of 129 `main` commits (33 Haiku 5.5, 92 Sonnet 5.5). Harmless; see S9.
- Publication strategy: publish `main` only (clean history), plus tags. Never push `tmp/*`, `worktree-*` or other branches. `git push origin main`.

## 6. Distribution notes

All of this section is **unverified** (external prices, service terms and tool behaviour, not re-checked in this pass).

- GPL-3.0 binaries (Windows/macOS/Linux): offer corresponding source (public repo + release tag satisfies it), ship `LICENSE` and `THIRD_PARTY_LICENSES.md` in the bundle, show the licence in About (done in `e245519`).
- Windows build via cargo-xwin downloads the Microsoft CRT/Windows SDK headers/libs: the built binaries may be distributed; do not redistribute the SDK. The NSIS installer downloads the WebView2 bootstrapper at install time (permitted, to be checked).
- macOS: ad-hoc signing gives Gatekeeper warnings; notarisation needs an Apple Developer account (first pass: USD 99/yr). Windows: unsigned gives SmartScreen warnings; options are a paid certificate or SignPath Foundation (first pass: free for qualifying open-source projects). Both are shareholder decisions (CLAUDE.md: ask before paid services/secrets).
- Release workflow (`.github/workflows/release.yml`, on main since `e245519`, actions SHA-pinned): uses `GITHUB_TOKEN` only; commented optional secrets for Apple and Windows signing. Actions are free for public repos (first pass).
- Encryption/export: no cryptography in the app beyond what the OS/WebView provides; no export-classification action expected (counsel if unsure). Patents: none known (first pass).

## 7. Repository settings and first-release checklist (superseded)

Superseded by [publishing.md](publishing.md), the current step-by-step checklist. The original list here used the old repository description and the pre-decision order of steps.

## 8. Files added or changed by the first audit commit (`a974c9a`)

**PR summary (for the eventual PR; not pushed):** Adds the audit, licence files, NOTICE, third-party licence list, security and community files, and a README pointer section with the licence links and an AI-assistance note. The Arduino trademark disclaimer was already on main (README.md:131-132) and is not changed here. No Rust, TypeScript or Svelte source is changed.

Added: `docs/legal-audit.md`, `LICENSE`, `LICENSE-MIT`, `LICENSE-APACHE`, `NOTICE`, `THIRD_PARTY_LICENSES.md`, `deny.toml`, `deny-core.toml`, `REUSE.toml` (draft), `SECURITY.md`, `CODE_OF_CONDUCT.md` (Contributor Covenant 2.1, contact points to private GitHub reporting), `.github/ISSUE_TEMPLATE/{bug_report.md,feature_request.md,config.yml}`.
Changed: `core/LICENSE-APACHE` (full text), `CONTRIBUTING.md` (DCO section), `README.md` (adds 5 lines only: pointers to LICENSE, LICENSE-MIT, LICENSE-APACHE, THIRD_PARTY_LICENSES.md, NOTICE and this audit, plus the AI-assistance note; verified with `git diff main...docs/legal-audit-2 -- README.md`), `.gitignore` (`.DS_Store`, `reference/`), `Cargo.toml` metadata of core, engine, discovery, tools/board-art, desktop/src-tauri (adds `repository`; `license` fields already existed and are SPDX), `core/.DS_Store` removed from the index.
No source code is modified (Cargo.toml metadata only).

## 9. Decisions for the shareholder (all decided; see the status table at the top)

The text below is the original decision brief with its recommendations. D8 (MIT holder name) and D9 (keep this document public) were added later and are in the status table only.

- D1. Board art branding: strip the brand strings listed in B4 from the generator output and rename the boards, or accept the risk? (Recommended: strip; cost is one regeneration from the local CAD files.)
- D2. Product name: keep "Pinboard" with the tagline, or rename before publishing? (Recommended: keep, with the tagline; run a register search first, which this audit did not do.)
- D3 (Status: Implemented: opt-in, default off; decided 2026-12-16, branch feat/vidpid-opt-in). Arduino VID/PID 0x2341 (0x0043 Uno, 0x0042 Mega) in the virtual port, in code on main (see section 4 for the file list). Options: (a) keep as default with a compatibility disclaimer; (b) opt-in setting, default OFF; (c) drop, user picks the board manually. **Recommended: (b), default OFF**, with one manual run in the Arduino IDE 2.x of the default path before release; fall back to (a) with disclaimer or written permission from Arduino if that run fails. Rationale: keeps the only tested zero-click path, makes no vendor-identity claim in the default build, and matches the 2026-11-23 "MAY" decision as opt-in (ROADMAP.md:145).
- D4. Firmware hex policy: keep with NOTICE (a), build in CI (b), or hand-written fixtures (c)?
  - Recommended: (b) build the hex files in CI from the `.ino` sources with arduino-cli, attach the LGPL notice and a source pointer, and keep the committed hex only as test fixtures with a NOTICE entry, since they are not bundled in the app, so binaries stay out of git.
- D5. History strategy: publish `main` only; rewrite author/committer email to the GitHub noreply address, or keep the shareholder's business email address?
  - Recommended: publish `main` only, and rewrite author/committer email to `<id>+lukaspilsl@users.noreply.github.com` (the numeric `<id>` comes from the shareholder's GitHub account settings; it is a placeholder here) before the first push, using `git filter-repo --mailmap` on a fresh clone (never on the working repo), accepting that commit hashes change, because nobody has clones yet and the business address then never goes public.
- D6. Contributions: DCO (drafted) vs CLA; accept the GPL/MIT split as documented.
  - Recommended: DCO sign-off (already drafted in `CONTRIBUTING.md`) rather than a CLA, because it needs no paperwork or signing service and is enough for a GPL project where contributors keep their copyright.
- D7. Signing: Apple notarisation (paid), Windows certificate or SignPath (free for OSS), or ship unsigned first.
  - Recommended: ship unsigned as a pre-release first, with the macOS right-click Open / `xattr` and Windows SmartScreen notes in the README; apply for SignPath Foundation (free for open source) for Windows; consider the Apple Developer Program ($99/yr, shareholder decision) once there are users, because paid signing is only worth it when users need it.
