#!/usr/bin/env bash
# Set the release version shared by every crate ([workspace.package].version) and date the changelog.
set -euo pipefail

new_version="${1:?usage: scripts/bump-version.sh <new-version>}"
if ! echo "$new_version" | grep -qE '^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$'; then
  echo "::error::'${new_version}' doesn't look like a semver version (X.Y.Z)" >&2
  exit 1
fi

cd "$(git rev-parse --show-toplevel)"

old_version="$(awk '/^\[workspace\.package\]/{f=1;next} /^\[/{f=0} f && /^version *= /{gsub(/version *= *"|"/,""); print; exit}' Cargo.toml)"
if [[ -z "$old_version" ]]; then
  echo "::error::Couldn't find [workspace.package].version in Cargo.toml" >&2
  exit 1
fi

awk -v new="$new_version" '/^\[/{f=($0=="[workspace.package]")} f && !done && /^version *= *"/{sub(/"[^"]*"/, "\"" new "\""); done=1} {print}' Cargo.toml > Cargo.toml.tmp
mv Cargo.toml.tmp Cargo.toml
# Path dependencies on the data crates carry a literal version, which crates.io requires.
sed -i.bak "/path = \"data-crates\//s/version = \"[^\"]*\"/version = \"${new_version}\"/" Cargo.toml
rm -f Cargo.toml.bak

# Moves the [Unreleased] notes under the new version and leaves an empty [Unreleased] above.
awk -v v="$new_version" -v d="$(date -u +%F)" \
  '!done && /^## \[Unreleased\]/ {print; print ""; print "## [" v "] - " d; done=1; next} {print}' CHANGELOG.md > CHANGELOG.md.tmp
mv CHANGELOG.md.tmp CHANGELOG.md

# Refreshes Cargo.lock for the new workspace versions.
cargo metadata --format-version 1 >/dev/null

echo "Bumped ${old_version} -> ${new_version}:"
git diff --stat -- Cargo.toml Cargo.lock CHANGELOG.md | tail -5
