# AGENTS.md

Instructions for coding agents. The rules live in [`CLAUDE.md`](CLAUDE.md); follow it. Human contributors: see [`.github/CONTRIBUTING.md`](.github/CONTRIBUTING.md).

Key points
- Output parity with C eSpeak NG is the goal. Ratchets (`tests/golden`, `tests/lint`) only go down. `tests/parity/parity.py` compares a change with its base and C and reports regressions.
- Crate names are `espeak-ng-oxide*`; the Rust library name is `espeak_ng`. The directory `espeak-ng-data/` is data, not a crate.
- One workspace version, set by `scripts/bump-version.sh`; never edit it by hand.
- Do not hand-edit `data-crates/`; run `scripts/generate_dict_crates.py`.
- Update docs in the same change as the code (README, PUBLISHING, CHANGELOG, doc comments).
- Never commit or push unless asked. No AI-authorship text in commits or PRs.
