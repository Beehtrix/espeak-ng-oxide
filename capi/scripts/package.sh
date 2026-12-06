#!/bin/bash
# Install the C library under PREFIX as a drop-in libespeak-ng:
#   lib/libespeak-ng.so.1, lib/libespeak-ng.so (macOS: libespeak-ng.1.dylib,
#   libespeak-ng.dylib), lib/libespeak-ng.a,
#   lib/pkgconfig/espeak-ng.pc, include/espeak-ng/*.h, include/espeak/speak_lib.h
#
# usage: capi/scripts/package.sh <prefix> [<cargo profile dir, default target/release>]
# Build first with: cargo build --release -p espeak-ng-oxide-capi
set -eu
unset CDPATH

prefix=${1:?usage: package.sh <prefix> [profile-dir]}
mkdir -p "$prefix"
prefix=$(cd "$prefix" && pwd)
here=$(cd "$(dirname "$0")/.." && pwd)
profile=${2:-"$here/../target/release"}
version=$(sed -n 's/^pub const VERSION: &str = "\(.*\)";/\1/p' "$here/src/ops.rs")
[[ -n "$version" ]] || { echo "package.sh: no VERSION in capi/src/ops.rs" >&2; exit 1; }

mkdir -p "$prefix/lib/pkgconfig" "$prefix/include/espeak-ng" "$prefix/include/espeak"
if [[ "$(uname -s)" == Darwin ]]; then
  built=libespeak_ng_capi.dylib
  soname=libespeak-ng.1.dylib
  linkname=libespeak-ng.dylib
else
  built=libespeak_ng_capi.so
  soname=libespeak-ng.so.1
  linkname=libespeak-ng.so
fi
cp "$profile/$built" "$prefix/lib/$soname"
if [[ "$(uname -s)" == Darwin ]]; then
  install_name_tool -id "$prefix/lib/$soname" "$prefix/lib/$soname"
fi
ln -sf "$soname" "$prefix/lib/$linkname"
cp "$profile/libespeak_ng_capi.a" "$prefix/lib/libespeak-ng.a"
cp "$here"/include/espeak-ng/*.h "$prefix/include/espeak-ng/"
cp "$here/include/espeak/speak_lib.h" "$prefix/include/espeak/speak_lib.h"

while IFS= read -r line; do
  line=${line//@PREFIX@/$prefix}
  line=${line//@VERSION@/$version}
  printf '%s\n' "$line"
done < "$here/espeak-ng.pc.in" > "$prefix/lib/pkgconfig/espeak-ng.pc"
echo "installed libespeak-ng $version to $prefix"
