#!/usr/bin/env bash
# Puts a release build and the libraries it loads for CorelDRAW import (libcdr, librevenge,
# ICU, lcms2) in one folder, with lib/ on the binary's search path. vpk turns it into the AppImage.
# The C and C++ runtimes and the window-system libraries come from the user's system.
#
# Usage: package-linux.sh <binary> <out dir>   (makes "<out dir>/vector-studio")
set -euo pipefail

bin=$1 out=$2
dir="$out/vector-studio"
rm -rf "$dir"
mkdir -p "$dir/lib"
cp "$bin" "$dir/vector-studio"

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

echo "packaged $dir with $(find "$dir/lib" -type f | wc -l | tr -d " ") bundled libraries"
