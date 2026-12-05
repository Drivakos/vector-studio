#!/usr/bin/env bash
# Wraps a release build in "Vector Studio.app", which vpk then turns into the .pkg installer
# and the portable zip.
# Every non-system library the binary loads (libcdr and what it pulls in from Homebrew)
# is copied into Contents/Frameworks and relinked there, so the app runs without Homebrew.
#
# Usage: package-macos.sh <binary> <version> <out dir>   (makes "<out dir>/Vector Studio.app")
# The icon is vector-studio/app/assets/icon/AppIcon.icns, found from this script's folder.
# The binary must be linked with -headerpad_max_install_names so its load paths can be rewritten.
set -euo pipefail

bin=$1 version=$2 out=$3
app="$out/Vector Studio.app"
rm -rf "$app"
frameworks="$app/Contents/Frameworks"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources" "$frameworks"
cp "$bin" "$app/Contents/MacOS/vector-studio"
cp "$(dirname "$0")/../../vector-studio/app/assets/icon/AppIcon.icns" "$app/Contents/Resources/AppIcon.icns"

cat > "$app/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>Vector Studio</string>
  <key>CFBundleDisplayName</key><string>Vector Studio</string>
  <key>CFBundleIdentifier</key><string>io.github.drivakos.vector-studio</string>
  <key>CFBundleExecutable</key><string>vector-studio</string>
  <key>CFBundleIconFile</key><string>AppIcon</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>CFBundleVersion</key><string>$version</string>
  <key>LSMinimumSystemVersion</key><string>11.0</string>
  <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
EOF

# The libraries `file` loads that macOS doesn't ship, one "<reference> <resolved path>" per line.
deps() {
  local file=$1 origin=$2
  otool -L "$file" | tail -n +2 | awk '{print $1}' | while read -r ref; do
    case $ref in
      /usr/lib/* | /System/*) continue ;;
      @loader_path/*) echo "$ref $(dirname "$origin")/${ref#@loader_path/}" ;;
      @executable_path/* | @rpath/*) continue ;; # already bundled, or the binary's own
      *) echo "$ref $ref" ;;
    esac
  done
}

# Walk the dependency tree: copy each library once, point every reference at the copy.
queue=("$app/Contents/MacOS/vector-studio|$bin")
while ((${#queue[@]})); do
  entry=${queue[0]}
  queue=("${queue[@]:1}")
  file=${entry%%|*} origin=${entry#*|}
  while read -r ref path; do
    [[ -n $ref ]] || continue
    name=$(basename "$ref")
    if [[ $file == "$app/Contents/MacOS/"* ]]; then
      install_name_tool -change "$ref" "@executable_path/../Frameworks/$name" "$file"
    else
      install_name_tool -change "$ref" "@loader_path/$name" "$file"
    fi
    if [[ ! -e $frameworks/$name ]]; then
      cp -L "$path" "$frameworks/$name"
      chmod u+w "$frameworks/$name"
      install_name_tool -id "@loader_path/$name" "$frameworks/$name"
      queue+=("$frameworks/$name|$(realpath "$path")")
    fi
  done < <(deps "$file" "$origin")
done 2> >(grep -v 'invalidate the code signature' >&2)

# Rewriting load paths breaks the signatures; Apple silicon refuses to run unsigned code.
for lib in "$frameworks"/*; do [[ -e $lib ]] && codesign --force --sign - "$lib"; done
codesign --force --sign - "$app"

# Fail here, not on someone's Mac, if anything still points outside the bundle.
if otool -L "$app/Contents/MacOS/vector-studio" "$frameworks"/* 2>/dev/null | grep -E '^[[:space:]]+/(opt|usr/local)/'; then
  echo "error: unbundled library references remain" >&2
  exit 1
fi

echo "packaged $app with $(find "$frameworks" -type f | wc -l | tr -d " ") bundled libraries"
