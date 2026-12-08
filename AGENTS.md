# espeak-ng-oxide

Pure Rust port of eSpeak NG. C `espeak-ng` is the oracle; match its output byte for byte where the ratchets measure it. Human contributors: see [`.github/CONTRIBUTING.md`](.github/CONTRIBUTING.md).

# Rust Standards
- Return `Result`; no `.unwrap()`/`.expect()`/panics on reachable paths outside `#[cfg(test)]`. `tests/lint/check.py` ratchets this; never raise `tests/lint/ceilings.json`.
- The library is `#![forbid(unsafe_code)]` unless the `c-oracle` feature is on. Unsafe belongs to `capi/` and the oracle only. Every `unsafe fn` has a `# Safety` doc; every `unsafe {}` has a `// SAFETY:` comment.
- Keep the C function boundaries when porting from the reference; name the C function in the commit or test. This beats any general function-size rule: split a ported function only when `tests/parity/parity.py run --base <pre-split commit> --new <post-split commit>` reports no regression. A base of `origin/main` misses a fix that the split undoes.
- Port state lifetimes, not only values: for each setting, match which C call sets, resets or carries it across voice selection, SSML `<voice>`, successive `espeak_Synth` calls and a callback stop. Getters return only what a caller set.
- C ABI `# Safety` docs state how long a pointer must stay valid after the call returns (e.g. the `FILE *` kept by `espeak_SetPhonemeTrace`).
- Scripts and workflows capture exit statuses explicitly: call functions inside a conditional, record `$?` before `set -e` aborts, and apply time budgets to every retry and sleep.
- No comments by default; no commented-out code.

# Layout
- `src/` library; `capi/` C ABI (`libespeak-ng` drop-in); `data-crates/` 125 generated data crates; `espeak-ng-data/` the working copy of the data (not a crate, do not rename).
- Packages are named `espeak-ng-oxide`, `espeak-ng-oxide-capi`, `espeak-ng-oxide-data-*`. The library is imported as `espeak_ng`. Binaries keep their names (`espeak-ng-rs`, `espeak-ng`).
- Regenerate data crates with `scripts/generate_dict_crates.py`; never hand-edit them.

# Versions and releases
- One version for every crate: `[workspace.package].version` in the root `Cargo.toml`. Change it only through `scripts/bump-version.sh` (the Prepare release workflow runs it). See `PUBLISHING.md`.

# Verification gates
- `cargo fmt --all -- --check`
- `cargo clippy --locked --all-targets -- -D warnings`
- `python3 -I tests/lint/check.py`
- `cargo test --release --no-fail-fast -p espeak-ng-oxide` and `cargo test --locked --release -p espeak-ng-oxide-capi`
- Behaviour changes: `python3 -I tests/golden/check.py` and `tests/golden/wav_events.py` (see `tests/golden/README.md`). Ceilings only go down.
- Behaviour changes also run `python3 -I tests/parity/parity.py run --base origin/main --new HEAD --gates` (see `tests/parity/README.md`); use `--new .` for uncommitted changes. Any `regression` fails the change.
- Use `--ceilings` in place of `--gates` only when all of these hold: the tree is clean; `HEAD` is pushed; `HEAD` contains `origin/main` after a fetch (pull request runs test the merge with the base); `gh run list --commit "$(git rev-parse HEAD)"` shows `CI`, `golden` and `Rust Lint` completed with `success`; and the change touches nothing under `data-crates/` (CI runs neither their tests nor their clippy). The parity rows always run: the `parity` workflow is not yet a required check.
- A parity run with `--gates` can take over 30 minutes: run it in the background with output to a log, and continue an interrupted one with `--resume <id>` instead of starting over.
- Behaviour tests compare rendered output (sample counts or bytes) with the C oracle across call sequences, not getters. They fail on synthesis errors or empty output and share no engine state with other tests.
- Never edit a test to make it pass.

# Docs
- Keep docs current in the same change as the code: `README.md`, `PUBLISHING.md`, `CHANGELOG.md`, `AGENTS.md`, `.github/CONTRIBUTING.md` and doc comments. Renamed crates, features, flags, commands or workflows are updated everywhere they appear.
- The site source is `docs/` (Antora component `espeak-ng-oxide`, published at zirekhq.github.io). Pages that change with a feature, flag or command live in `docs/modules/ROOT/pages/`; pushes to `main` touching `docs/**` rebuild the site.
- Check every docs claim against C, a fixture or a real command run: CLI flags, required arguments, events in SSML mode, and anything that overwrites the data directory.
- Verify docs after editing: `cargo test --doc -p espeak-ng-oxide`, and grep for stale names and dead links.

# Git
- Conventional Commit titles with the issue id: `fix: subject (#123)` or `NO_ISSUE`. Branches `<type>/<issue>_<snake_case>`.
- Update `CHANGELOG.md` under `[Unreleased]`. See `.github/CONTRIBUTING.md`.
