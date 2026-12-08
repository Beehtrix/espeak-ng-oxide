"""Decides whether a change needs the parity comparison.

    git diff -z --name-only <base> <head> | python3 -I tests/parity/ci.py

Reads NUL-separated paths and prints "true" or "false". Only paths under `docs/`
or ending in `.md` are skipped; an empty list runs the comparison.
"""
import sys


def is_documentation(path):
    return path.startswith("docs/") or path.endswith(".md")


def needs_comparison(paths):
    return not paths or not all(map(is_documentation, paths))


def main():
    given = sys.stdin.buffer.read().decode("utf-8", "surrogateescape")
    print("true" if needs_comparison([path for path in given.split("\0") if path]) else "false")
    return 0


if __name__ == "__main__":
    sys.exit(main())
