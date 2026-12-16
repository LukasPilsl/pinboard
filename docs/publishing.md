# Publish checklist

Step-by-step list for the shareholder. No agent has run any of these steps: no remote exists, nothing was pushed and no GitHub repository was created. Background and evidence: [legal-audit.md](legal-audit.md). Release mechanics: [release.md](release.md).

Do the sections in order. Never run the history rewrite in your working repository, only in the fresh clone.

## 1. Final local verification

Run in the working repository on `main` (clean tree):

```sh
git status --short                      # must print nothing
cargo build --workspace
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --check
cargo deny check                        # needs cargo-deny; same as the CI job
cargo deny --manifest-path core/Cargo.toml --config deny-core.toml check licenses   # core stays MIT/Apache only
gitleaks dir . --no-banner              # working tree
(cd desktop/ui && npm ci && npm test)
```

Open-item reminders before you go on (see the status table in [legal-audit.md](legal-audit.md)):

- Run the trademark search for "Pinboard" yourself (USPTO, EUIPO, classes 9 and 42; search terms are in the audit).
- Do one manual run in the real Arduino IDE 2.x with the default setting (VID/PID off): pick the board under Tools > Board, Upload, open the Serial Monitor.

## 2. Rewrite the history on a fresh clone

Commit hashes change. Nobody has clones yet, so this is harmless now and not later. Needs [git-filter-repo](https://github.com/newren/git-filter-repo) (`brew install git-filter-repo`).

```sh
git clone --no-local --single-branch --branch main /path/to/pinboard ../pinboard-publish
cd ../pinboard-publish
```

Find the address to replace (do not paste it anywhere public):

```sh
git log --format=%ae | sort -u
```

Create `mailmap.txt` outside the clone (for example `../mailmap.txt`), one line, with `<business-email>` replaced by the address printed above. It maps both author and committer, because `filter-repo --mailmap` applies to both:

```
Lukas Pilsl <187328582+LukasPilsl@users.noreply.github.com> Pinboard <business-email>
```

```sh
git filter-repo --mailmap ../mailmap.txt
```

Verify (every line must show only the noreply address):

```sh
git log --all --format='%an <%ae> | %cn <%ce>' | sort -u
```

Then scan the rewritten clone:

```sh
gitleaks git . --no-banner                      # history
gitleaks dir . --no-banner                      # working tree
# the business email string and personal paths must not appear anywhere in the history:
git log --all -p --text | grep -c -F -e '<business-email>' -e '/Users/<your-home-directory-name>'   # expect 0
```

(Fake test fixtures such as `/Users/demo/Pinboard` are fine.) Also run `git log --all --format=%B | grep -i 'review@local'`: expect nothing, because only `main` was cloned.

If anything is found, stop and fix it in a new clone; do not push.

Set the identity for future commits (in the publish clone, and in your working repository):

```sh
git config user.name "Lukas Pilsl"
git config user.email "187328582+LukasPilsl@users.noreply.github.com"
```

In GitHub, Settings > Emails, turn on "Keep my email addresses private" and "Block command line pushes that expose my email".

## 3. Create the repository and push

1. On GitHub (account `LukasPilsl`, numeric id 187328582) create a new **public** repository named `pinboard`: owner `lukaspilsl`/`LukasPilsl`, no README, no licence, no .gitignore (it must be empty). The name was free on 2026-12-16.
2. In the publish clone:

```sh
git remote add origin git@github.com:LukasPilsl/pinboard.git      # or https://github.com/LukasPilsl/pinboard.git
git push -u origin main
git push origin --tags                                            # there are no tags yet; harmless
```

Push only `main` and tags. Never run `git push --all` or `--mirror`, and never push `tmp/*` or `worktree-*` branches (the publish clone has only `main`, which is the point of the single-branch clone).

3. Check that the default branch is `main`, that the Actions tab shows the CI workflow running, and that the commit authors show your account.

## 4. Repository settings

Settings and where to find them:

- [ ] About (gear on the front page): description `Pinboard — a circuit simulator for Arduino boards`; topics `arduino`, `simulator`, `avr`, `emulator`, `tauri`, `rust`, `svelte`, `electronics`.
- [ ] Features: Issues on, Discussions on, Wiki off, Projects off.
- [ ] Security: private vulnerability reporting on (SECURITY.md points to it); Dependabot alerts and security updates on. There is no `dependabot.yml` yet: add one (cargo, npm, github-actions) in a later PR if you want version updates.
- [ ] Actions: enabled, workflow permissions read-only by default (the release job asks for `contents: write` itself).
- [ ] Branch protection (or ruleset) on `main`: require a pull request, require status checks (after the first CI run pick the CI jobs `rust`, `cargo deny`, `gitleaks`, `ui` and `dco`), block force pushes and deletion. For a solo project you may skip the pull-request requirement but keep the rest.
- [ ] Require sign-off on web commits (Settings > General) so the DCO check passes for web edits. Contributors use `git commit -s`; the `dco` workflow checks every commit of a pull request.

## 5. First release

The release workflow (`.github/workflows/release.yml`) starts on tags matching `v*` and creates a **draft pre-release**. The tag must match the app version.

1. Bump the version everywhere to the release number: `version` in the five `Cargo.toml` files (`core`, `engine`, `discovery`, `tools/board-art`, `desktop/src-tauri`), `desktop/ui/package.json` and `desktop/src-tauri/tauri.conf.json`. The tree is at `0.1.0` today; if you keep `0.1.0` there is nothing to bump. Commit, signed off (`git commit -s`).
2. Regenerate `THIRD_PARTY_LICENSES.md` with `cargo about` if the dependency set changed (it is a committed file).
3. In the publish clone, tag and push: `git tag v0.1.0 && git push origin v0.1.0`. A tag like `v0.1.0-pre` also matches `v*`, but then every version file above must say `0.1.0-pre` too. The release is already marked pre-release by the workflow, so plain `v0.1.0` is simpler.
4. CI builds macOS (arm64, x86_64, universal), Windows x64 and Linux (x86_64, aarch64) and attaches the installers and `SHA256SUMS` to a draft.
5. Review the draft: all installers present, `SHA256SUMS` matches (`shasum -a 256 -c`), each bundle shows the About dialog and licence texts, source tag link in the notes.
6. In the notes state that the builds are **unsigned** (macOS: right-click Open or `xattr -dr com.apple.quarantine`; Windows: SmartScreen More info, Run anyway) and that the Windows virtual serial port is not available yet.
7. Publish the draft (keep "pre-release" ticked).

## 6. What not to publish

Check that each is ignored in the working repository with `git check-ignore -v <path>`:

| Path | Why | Ignored by (verified 2026-12-16) |
|------|-----|-------------------------|
| `.claude/` | agent config and worktrees | `.gitignore:2` |
| `reference/` | 95 MB of third-party datasheets, design zips, reference emulators | `.gitignore:16` |
| `target/` | build output | `.gitignore:1` |
| `desktop/ui/node_modules/` | dependencies | `.gitignore:6` |
| `.DS_Store` | macOS metadata | `.gitignore:12` |

Internal process files: `CLAUDE.md` (the company's operating rules for the agents) and `ROADMAP.md` (internal plan, decisions and status) are **tracked on `main` today**, so they will be public in the published history. Both are linked from the README or CONTRIBUTING (`ROADMAP.md`). This is your decision: publish them as they are (transparency, shows how the project is run), or remove them from the tree and the history before step 2 (needs a rewrite of the working repository's history or a `git filter-repo --path CLAUDE.md --path ROADMAP.md --invert-paths` in the publish clone, plus removing the README and CONTRIBUTING links). No agent has changed them.

## 7. After publication

- [ ] Apply to [SignPath Foundation](https://signpath.org/) for free code signing of Windows builds (open-source projects; needs the public repository and the release workflow).
- [ ] Consider an Apple Developer ID and notarisation (paid yearly account, your decision). Ask before any paid service or stored secret.
- [ ] Optional: announce in the Arduino forum, only as an independent project "for Arduino boards", never with Arduino logos.
- [ ] Repeat the trademark search if you did not do it before the first release; revisit the name before any registered mark or commercial distribution.
- [ ] Run `reuse lint` and fix the gaps (no `LICENSES/` directory yet), generate full Rust crate licence texts with `cargo about`, set a Tauri CSP.
- [ ] Optional: reserve the crate names `pinboard-core`, `pinboard-engine`, `pinboard-discovery`, `pinboard-desktop` and `board-art` on crates.io (free on 2026-12-16).
