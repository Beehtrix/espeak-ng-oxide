#!/usr/bin/env bash
# Print the next release version from Conventional Commit subjects since the last release tag.
# Exit 0 with the version, 1 when nothing release-worthy landed, 2 when no tag exists.
# While the major version is 0 a breaking change bumps the minor and a feature bumps the patch,
# matching Cargo's semver rules for 0.x.
set -euo pipefail

last_tag="$(git tag --list 'v*' --merged HEAD --sort=-v:refname | grep -E '^v(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$' | head -1 || true)"
if [[ -z "$last_tag" ]]; then
  echo "::error::No vX.Y.Z tag found to compute the next version from" >&2
  exit 2
fi

version="${last_tag#v}"
major="${version%%.*}"
rest="${version#*.}"
minor="${rest%%.*}"
patch="${rest#*.}"

subjects="$(git log "${last_tag}..HEAD" --pretty='%s')"
bodies="$(git log "${last_tag}..HEAD" --pretty='%b')"

if [[ -z "$subjects" ]]; then
  echo "::notice::No commits since ${last_tag} -- nothing to release" >&2
  exit 1
fi

bump=""
while IFS= read -r subject; do
  [[ -z "$subject" ]] && continue
  if echo "$subject" | grep -qE '^[a-zA-Z]+(\([^)]*\))?!:'; then
    bump="major"
    break
  fi
  if echo "$subject" | grep -qE '^feat(\([^)]*\))?:'; then
    [[ "$bump" != "major" ]] && bump="minor"
    continue
  fi
  if echo "$subject" | grep -qE '^(docs|chore|style|refactor|test|ci|build|perf)(\([^)]*\))?:'; then
    continue
  fi
  [[ -z "$bump" ]] && bump="patch"
done <<< "$subjects"

if echo "$bodies" | grep -qE '^BREAKING[ -]CHANGE:'; then
  bump="major"
fi

if [[ -z "$bump" ]]; then
  echo "::notice::Only docs/chore/style/refactor/test/ci/build/perf commits since ${last_tag} -- nothing to release" >&2
  exit 1
fi

if [[ "$major" -eq 0 ]]; then
  case "$bump" in
    major) bump="minor" ;;
    minor) bump="patch" ;;
    *) ;;
  esac
fi

case "$bump" in
  major) echo "$((major + 1)).0.0" ;;
  minor) echo "${major}.$((minor + 1)).0" ;;
  *) echo "${major}.${minor}.$((patch + 1))" ;;
esac
