#!/usr/bin/env bash
# Puts a release build and the libraries it loads for CorelDRAW import (libcdr, librevenge,
# ICU, lcms2) in one folder, with lib/ on the binary's search path, and tars it up.
# The C and C++ runtimes and the window-system libraries come from the user's system.
#
# Usage: package-linux.sh <binary> <out.tar.gz>
# The icon goes in as vector-studio.png, from vector-studio/app/assets/icon/png/.
set -euo pipefail

bin=$1 out=$2
work=$(mktemp -d)
dir="$work/vector-studio"
mkdir -p "$dir/lib"
cp "$bin" "$dir/vector-studio"
cp "$(dirname "$0")/../../vector-studio/app/assets/icon/png/vector-studio-256.png" "$dir/vector-studio.png"

ldd "$bin" | awk '/=> \// {print $3}' | grep -E '/lib(cdr|revenge|icu|lcms2)[^/]*$' | while read -r lib; do
  cp -L "$lib" "$dir/lib/"
done
[[ -n $(ls "$dir/lib") ]] || { echo "error: no libcdr libraries found to bundle" >&2; exit 1; }

# $ORIGIN is for the loader, not the shell.
# shellcheck disable=SC2016
{
  patchelf --set-rpath '$ORIGIN/lib' "$dir/vector-studio"
  for lib in "$dir"/lib/*; do patchelf --set-rpath '$ORIGIN' "$lib"; done
}

# Fail here if a bundled library still resolves outside the folder.
if ldd "$dir/vector-studio" | grep -E 'lib(cdr|revenge|icu|lcms2)' | grep -v "$dir/lib/"; then
  echo "error: bundled libraries are not picked up" >&2
  exit 1
fi

tar -C "$work" -czf "$out" vector-studio
echo "packaged $out with $(find "$dir/lib" -type f | wc -l | tr -d " ") bundled libraries"
