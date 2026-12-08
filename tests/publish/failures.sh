#!/usr/bin/env bash
# Runs a copy of scripts/publish.sh in a scratch tree with stub cargo and curl and
# checks that it exits non-zero when it cannot tell what to publish.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
WORK=$(mktemp -d "${TMPDIR:-/tmp}/publish-failures.XXXXXX")
trap 'rm -rf "$WORK"' EXIT

TREE="$WORK/tree"
mkdir -p "$WORK/bin" "$TREE/scripts"
cp "$ROOT/scripts/publish.sh" "$TREE/scripts/"
: >"$TREE/Cargo.toml"

cat >"$WORK/bin/cargo" <<'STUB'
#!/bin/sh
case "$1" in
    metadata) [ -z "$STUB_METADATA_FAILS" ] || exit 101
        echo '{"packages":[{"name":"espeak-ng-oxide","version":"1.0.0","publish":null}]}' ;;
    publish) : ;;
esac
STUB
cat >"$WORK/bin/curl" <<'STUB'
#!/bin/sh
[ -z "$STUB_CURL_FAILS" ] || exit 6
while [ $# -gt 0 ]; do [ "$1" != -o ] || : >"$2"; shift; done
echo 404
STUB
chmod +x "$WORK/bin/cargo" "$WORK/bin/curl"

export CARGO_REGISTRY_TOKEN=stub STATE_FILE="$WORK/state.tsv" INDEX_TIMEOUT=1
export STUB_METADATA_FAILS="" STUB_CURL_FAILS=""

reset_data() {
    rm -rf "$TREE/data-crates" "$TREE/espeak-ng-data"
    mkdir -p "$TREE/espeak-ng-data"
    echo phon >"$TREE/espeak-ng-data/phontab"
    echo en >"$TREE/espeak-ng-data/en_dict"
    own phonemes phontab
    own dict-en en_dict
    own dicts en_dict
    echo ru >"$TREE/espeak-ng-data/ru_dict"
    own dict-ru ru_dict
}

own() {
    local dir="$TREE/data-crates/espeak-ng-data-$1"
    mkdir -p "$dir/data"
    printf '[package]\nname = "espeak-ng-oxide-data-%s"\ninclude = ["data/%s"]\n' "$1" "$2" >"$dir/Cargo.toml"
    cp "$TREE/espeak-ng-data/$2" "$dir/data/$2"
}

run() {
    rc=0
    PATH="$WORK/bin:$PATH" bash "$TREE/scripts/publish.sh" "$@" >"$WORK/out.log" 2>&1 || rc=$?
}

failed=0
fail() { echo "FAIL: $*" >&2; sed 's/^/    /' "$WORK/out.log" >&2; failed=1; }

# expect_failure WHAT MESSAGE ARGS... - the run exits non-zero and says why.
expect_failure() {
    local what=$1 message=$2
    shift 2
    run "$@"
    if [ "$rc" -eq 0 ]; then fail "$what: exit 0"
    elif ! grep -qF -- "$message" "$WORK/out.log"; then fail "$what: no '$message' in the output"
    fi
}

reset_data
run plan
[ "$rc" -eq 0 ] || fail "a sound tree: exit $rc"
grep -qF "all data crates match" "$WORK/out.log" || fail "a sound tree: data check did not pass"

expect_failure "unknown --from" "no such crate" plan --from no-such-crate

STUB_METADATA_FAILS=1
expect_failure "failing crate list" "cargo metadata failed" plan
STUB_METADATA_FAILS=""

STUB_CURL_FAILS=1
expect_failure "failing registry query" "cannot query the index" plan
STUB_CURL_FAILS=""

publish=(publish --yes --allow-dirty --no-verify)

echo new >"$TREE/espeak-ng-data/xx_dict"
expect_failure "file in no crate" "xx_dict: owned by no data crate" "${publish[@]}"

reset_data
own dict-en phontab
expect_failure "file in two crates" "phontab: owned by 2 data crates" "${publish[@]}"

reset_data
rm "$TREE/data-crates/espeak-ng-data-dicts/data/en_dict"
expect_failure "dictionary missing from the aggregate" "en_dict: missing from espeak-ng-data-dicts" "${publish[@]}"

[ "$failed" -eq 0 ] || exit 1
echo "publish failures: ok"
