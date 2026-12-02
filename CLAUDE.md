# espeak-ng-oxide

Pure Rust port of eSpeak NG. C `espeak-ng` is the oracle; match its output byte for byte where the ratchets measure it.

# Rust Standards
- Return `Result`; no `.unwrap()`/`.expect()`/panics on reachable paths outside `#[cfg(test)]`. `tests/lint/check.py` ratchets this; never raise `tests/lint/ceilings.json`.
- The library is `#![forbid(unsafe_code)]` unless the `c-oracle` feature is on. Unsafe belongs to `capi/` and the oracle only. Every `unsafe fn` has a `# Safety` doc; every `unsafe {}` has a `// SAFETY:` comment.
- Keep the C function boundaries when porting from the reference; name the C function in the commit or test.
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
- Never edit a test to make it pass.

# Docs
- Keep docs current in the same change as the code: `README.md`, `PUBLISHING.md`, `CHANGELOG.md`, `CLAUDE.md`, `AGENTS.md`, `.github/CONTRIBUTING.md` and doc comments. Renamed crates, features, flags, commands or workflows are updated everywhere they appear.
- The site source is `docs/` (Antora component `espeak-ng-oxide`, published at zirekhq.github.io). Pages that change with a feature, flag or command live in `docs/modules/ROOT/pages/`; pushes to `main` touching `docs/**` rebuild the site.
- Verify docs after editing: `cargo test --doc -p espeak-ng-oxide`, and grep for stale names and dead links.

# Git
- Conventional Commit titles with the issue id: `fix: subject (#123)` or `NO_ISSUE`. Branches `<type>/<issue>_<snake_case>`.
- Update `CHANGELOG.md` under `[Unreleased]`. See `.github/CONTRIBUTING.md`.
