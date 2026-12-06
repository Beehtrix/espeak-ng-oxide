#!/usr/bin/env python3
"""Panic-lint ratchet.

Counts the places in the espeak-ng library, binaries and build script that
Clippy reports for each lint in LINTS. Fails if any count exceeds its ceiling in
tests/lint/ceilings.json, if a lint has no ceiling, or if Clippy itself fails.

    python3 -I tests/lint/check.py [--write-ceilings] [--show LINT]

--write-ceilings rewrites ceilings.json with the measured counts. It refuses to
raise a ceiling: a rise means new code that can panic.
"""
import argparse
import json
import subprocess
import sys
from collections import Counter
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
CEILINGS = HERE / "ceilings.json"
LINTS = ("clippy::indexing_slicing", "clippy::unwrap_used")


def clippy_command(lints):
    base = ["cargo", "clippy", "--locked", "-p", "espeak-ng-oxide", "--lib", "--bins",
            "--message-format=json", "--"]
    return base + [flag for lint in sorted(lints) for flag in ("-W", lint)]


def site(line, lints):
    """The (lint, file, line, column, end byte) of one Cargo JSON line, if it reports a counted lint."""
    record = json.loads(line)
    message = record.get("message") or {}
    lint = (message.get("code") or {}).get("code")
    if record.get("reason") != "compiler-message" or lint not in lints:
        return None
    span = next(s for s in message["spans"] if s["is_primary"])
    # `a[i][j]` reports two sites that start in the same column.
    return lint, span["file_name"], span["line_start"], span["column_start"], span["byte_end"]


def measure(lints):
    """The distinct sites per lint: a file shared by two targets counts once."""
    run = subprocess.run(clippy_command(lints), cwd=ROOT, stdout=subprocess.PIPE, text=True)
    if run.returncode:
        sys.exit(f"clippy failed with exit code {run.returncode}")
    return {s for s in (site(line, lints) for line in run.stdout.splitlines()) if s}


def verdict(count, ceiling):
    if count > ceiling:
        return "FAIL"
    return "LOWER THE CEILING" if count < ceiling else "OK"


def report(counts, ceilings):
    for lint, ceiling in sorted(ceilings.items()):
        print(f"{lint:28} {counts[lint]:6} sites  ceiling {ceiling}  {verdict(counts[lint], ceiling)}")
    return int(any(counts[lint] > ceiling for lint, ceiling in ceilings.items()))


def missing(ceilings):
    return sorted(set(LINTS) - set(ceilings))


def write_ceilings(path, measured):
    path = Path(path)
    old = json.loads(path.read_text(encoding="utf-8"))
    higher = [f"{lint}: {old[lint]} -> {count}" for lint, count in measured.items()
              if lint in old and count > old[lint]]
    if higher:
        print("refusing to raise a ceiling:", *higher, sep="\n  ")
        return 1
    path.write_text(json.dumps(measured, indent=2) + "\n", encoding="utf-8")
    return 0


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--write-ceilings", action="store_true")
    parser.add_argument("--show", metavar="LINT", help="list the sites of one lint")
    options = parser.parse_args()
    ceilings = json.loads(CEILINGS.read_text(encoding="utf-8"))
    if missing(ceilings):
        sys.exit(f"ceilings.json has no ceiling for: {', '.join(missing(ceilings))}")
    sites = measure(set(ceilings))
    counts = Counter(lint for lint, *_ in sites)
    for _, file, line, column, _ in sorted(s for s in sites if s[0] == options.show):
        print(f"{file}:{line}:{column}")
    if options.write_ceilings:
        return write_ceilings(CEILINGS, {lint: counts[lint] for lint in sorted(ceilings)})
    return report(counts, ceilings)


if __name__ == "__main__":
    sys.exit(main())
