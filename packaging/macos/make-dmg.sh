#!/usr/bin/env bash
# Makes Aria-<version>-macos-arm64.dmg: Aria.app beside a link to Applications.
# Usage, on a Mac, from the repository: packaging/macos/make-dmg.sh <version> <aria binary> <output folder>
set -euo pipefail

version="$1"
binary="$2"
out="$3"

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
app="$work/image/Aria.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources" "$out"

cp "$binary" "$app/Contents/MacOS/aria"
chmod 755 "$app/Contents/MacOS/aria"
sed "s/@VERSION@/$version/g" packaging/macos/Info.plist > "$app/Contents/Info.plist"
cp LICENSE-MIT LICENSE-APACHE THIRD_PARTY_NOTICES.md "$app/Contents/Resources/"

iconset="$work/aria.iconset"
mkdir "$iconset"
for size in 16 32 128 256; do
  sips -z "$size" "$size" assets/icon/aria-256.png --out "$iconset/icon_${size}x${size}.png" > /dev/null
done
for size in 16 32 128; do
  double=$((size * 2))
  sips -z "$double" "$double" assets/icon/aria-256.png --out "$iconset/icon_${size}x${size}@2x.png" > /dev/null
done
iconutil -c icns "$iconset" -o "$app/Contents/Resources/aria.icns"

# Apple silicon runs only signed code: an ad-hoc signature, not a developer's.
codesign --force --deep --sign - "$app"
codesign --verify --deep --strict "$app"

ln -s /Applications "$work/image/Applications"
dmg="$out/Aria-$version-macos-arm64.dmg"
# hdiutil now and then says "Resource busy" on a busy machine: try again.
for try in 1 2 3 4 5; do
  if hdiutil create -volname Aria -srcfolder "$work/image" -fs HFS+ -format UDZO -ov "$dmg"; then
    break
  fi
  [ "$try" -lt 5 ] || exit 1
  sleep 5
done
echo "$dmg"
