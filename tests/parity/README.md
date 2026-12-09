# Parity recheck

Builds two versions of the port, runs the same inputs through them and through C espeak-ng `f0fb11a8`, and reports what the newer version breaks. Linux only. Needs Python 3.12, Rust, `gcc` and `git`.

## First run

The C reference is built once and kept in `~/.cache/espeak-parity`. With `cmake` installed:

    export ESPEAK_C_REPO=~/path/to/espeak-ng
    python3 -I tests/parity/parity.py run --base origin/main --new HEAD

Without `cmake`, import an existing static build of that commit, built with the flags in `C_FLAGS` in `parity.py` (the script cannot verify them):

    python3 -I tests/parity/parity.py run --base origin/main --new HEAD --c-build <build> --c-src <source>

Both paths check every regular file in the `src/` tree of `f0fb11a8` first. Later runs need neither option.

## Run

    python3 -I tests/parity/parity.py run --base <ref|dir> --new <ref|dir> [--perf] [--gates|--ceilings]

`--base` and `--new` take a commit or a source directory; use a directory to test uncommitted work. A commit is extracted to the cache and built there.

| Option | Effect |
|--------|--------|
| `--seeds 9101,9202` | Input sets. The same seed gives the same inputs; use new seeds to hunt further. |
| `--rows`, `--lib-rows` | Command line and library rows per seed (6000 each). |
| `--langs en,cmn` | Restrict the voices. |
| `--shard 2/4` | Run only part 2 of 4 of the rows, known cases included. The 4 parts together run every row once. |
| `--shrink 15` | Regressions to reduce to a minimal text, per field. |
| `--resume <id>` | Continue a saved run by its id, with the arguments it was started with. Finished rows, timings and gates are reused; only unfinished rows rerun. An argument that conflicts with the saved one is refused. A ref is pinned to its commit when the run starts; a directory edited since then is refused unless you add `--force`. A forced run is marked in `runs`, and its verdict reads "forced resume, not guaranteed", because rows finished before the edit came from the old tree. |
| `--fresh` | Delete the saved C and `base` outputs of these builds before running. It deletes once per run, so `--resume` keeps what the run has saved since. |
| `--perf` | Time each shape in `rows.py` at 40,000 and 160,000 repeats (`-x` only). |
| `--gates` | Tests, clippy, golden checks and the parity self-test on `--new`, and no ceiling above `--base`. A ceiling key that `--new` dropped or renamed is reported; a newly added one is not compared. With `cargo-nextest` installed, the tests run under it, except those of `espeak-ng-oxide-capi` (gate `capi-tests`, still `cargo test`) and the doctests (gate `doctests`). |
| `--ceilings` | Only the ceiling comparison of `--gates`, for a commit whose CI already passed (conditions in [`AGENTS.md`](../../AGENTS.md)). |

Exit status: 0 clean, 1 findings, 2 setup failure. Each run is saved under an id in `~/.cache/espeak-parity/reports/<id>/` with its arguments and one line per finished row; the result is `report.json` there. The id is printed at the start.

    python3 -I tests/parity/parity.py runs                     # id, state, base -> new
    python3 -I tests/parity/parity.py run --resume <id>        # finish an interrupted run, or rebuild a finished report

## In CI

`.github/workflows/parity.yml` runs `--ceilings` with the rows split over four runners. The check named `parity` reports all of them.

| Trigger | Compares | Seeds |
|---------|----------|-------|
| Pull request | its head with the merge base. Skipped, with success, when only `docs/**` and `*.md` changed (`ci.py`). | `9101,9202` |
| Manual run | the chosen branch with the `base` input; without it, with the merge base with `main`, or on `main` with `main` of a week ago. | `9101,9202` |
| Nightly | `main` with `main` of a week ago. | new on every run |

A failed shard uploads `parity-report-<shard>`: the log, `report.json` and `run.json`. Run its `one` commands from the root of a checkout that holds both commits.

## Saved outputs

`run` saves what C and `base` print for each row in `~/.cache/espeak-parity/outputs/` and reuses it. The file is chosen by the C or `base` commit, the built binaries, their `espeak-ng-data`, `LANG`/`LC_*` and `parity.py`, so a change to any of them starts empty. After a system library upgrade, pass `--fresh`. A `base` directory is never saved, nor is a crash, timeout or missing WAV. Rows that name an `mb-` voice are never reused, because the key does not cover the MBROLA program or its voice files. Where `new` differs from the saved `base`, C and `base` run again before the row is judged. `--perf` timings and `one` use no saved output.

## Reading the result

Each row is run in `-x`, `--ipa` and `-w` (audio hash), or through the C API (`probe.c`) with events printed or hidden.

| Verdict | Meaning |
|---------|---------|
| `regression` | `base` matched C and `new` does not, or only `new` crashes or times out. Fails the run. |
| `fixed` | `new` matches C and `base` did not. |
| `wrong-changed` | Neither matches C and they differ. Read these when a change touches that path. |
| `wrong-unchanged` | Same wrong output in both. |
| `unstable` | The outputs changed on a second run; C seeds breath noise from the clock. |

Each regression is printed with a `one` command that replays it:

    python3 -I tests/parity/parity.py one --base <ref> --new <ref> --mode x --lang en --text='a!\xbb\n\n' --arg=--punct=,

"Known cases that differ from C" lists inputs from earlier rechecks of issue #10 that still do not match. Add a case to `KNOWN_CLI` or `KNOWN_LIB` in `rows.py` whenever a recheck finds one.

## Not covered

- Audio of voices with breath noise (`mn`): it differs on every C run, so no `-w` regression can show. The default voices leave them out.
- `--ipa` and `-w` timing, and shapes that need a prefix before the repeated part.
- The check that a timing test fails on a deliberately slow copy.
- Code review of the change.

Remove `~/.cache/espeak-parity/rs` to reclaim the build space, and `~/.cache/espeak-parity/outputs` to drop the saved outputs.
