#!/usr/bin/env bash
# Runs scripts/publish.sh against stub `cargo publish` and `curl` and checks the
# --max-runtime hand-off: exit 75 when the budget ends the run, nothing published
# when the budget cannot hold a publish, and no crate published twice on a resume.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
WORK=$(mktemp -d "${TMPDIR:-/tmp}/publish-budget.XXXXXX")
trap 'rm -rf "$WORK"' EXIT

REAL_CARGO=$(command -v cargo)
export REAL_CARGO PUBLISHED="$WORK/published" PUBLISH_LOG="$WORK/publish.log"
mkdir -p "$WORK/bin" "$PUBLISHED"

cat >"$WORK/bin/cargo" <<'STUB'
#!/bin/sh
if [ "$1" = publish ]; then
    touch "$PUBLISHED/$3"
    echo "$3" >>"$PUBLISH_LOG"
    exit 0
fi
exec "$REAL_CARGO" "$@"
STUB
cat >"$WORK/bin/curl" <<'STUB'
#!/bin/sh
out=""; url=""
while [ $# -gt 0 ]; do
    case "$1" in -o) out=$2; shift ;; http*) url=$1 ;; esac
    shift
done
if [ -e "$PUBLISHED/${url##*/}" ]; then printf '{"vers":"%s"}' "$STUB_VERSION" >"$out"; echo 200
else : >"$out"; echo 404; fi
STUB
chmod +x "$WORK/bin/cargo" "$WORK/bin/curl"

STUB_VERSION=$(cargo metadata --format-version 1 --no-deps | python3 -c '
import json, sys
print(next(p["version"] for p in json.load(sys.stdin)["packages"] if p["name"] == "espeak-ng-oxide"))')
export STUB_VERSION CARGO_REGISTRY_TOKEN=stub STATE_FILE="$WORK/state.tsv" INDEX_TIMEOUT=1

run() {
    PATH="$WORK/bin:$PATH" bash "$ROOT/scripts/publish.sh" publish --yes --allow-dirty \
        --skip-data-check --no-verify "$@" >"$WORK/out.log" 2>&1
}

fail() { echo "FAIL: $*" >&2; tail -20 "$WORK/out.log" >&2; exit 1; }
published() { find "$PUBLISHED" -type f | wc -l | tr -d ' '; }

rc=0; VERIFY_MARGIN_SECS=0 run --max-runtime 60 || rc=$?
[ "$rc" -eq 75 ] || fail "budget end exits $rc, want 75"
[ "$(published)" -eq 10 ] || fail "first run published $(published), want the burst of 10"

rc=0; VERIFY_MARGIN_SECS=0 run --max-runtime 60 || rc=$?
[ "$rc" -eq 75 ] || fail "resume exits $rc, want 75"
[ "$(published)" -eq 20 ] || fail "resume left $(published) published, want 20"
[ -z "$(sort "$PUBLISH_LOG" | uniq -d)" ] || fail "resume published a crate twice"

rm -rf "$PUBLISHED" && mkdir -p "$PUBLISHED"
rc=0; VERIFY_MARGIN_SECS=600 INDEX_TIMEOUT=300 run --max-runtime 800 || rc=$?
[ "$rc" -eq 75 ] || fail "reserve run exits $rc, want 75"
[ "$(published)" -eq 0 ] || fail "published $(published) crates with less budget than the index and verify reserve"

echo "publish budget: ok"
