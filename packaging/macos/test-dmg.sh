#!/usr/bin/env bash
# Installs Aria from its .dmg into a temporary folder and starts it, with a home folder of its own.
# Usage, on a Mac: packaging/macos/test-dmg.sh <version> <dmg>
set -euo pipefail

version="$1"
dmg="$2"

work="$(mktemp -d)"
pid=""
mounted=""
cleanup() {
  if [ -n "$pid" ]; then kill "$pid" 2> /dev/null || true; fi
  if [ -n "$mounted" ]; then hdiutil detach "$work/mount" -force > /dev/null || true; fi
}
trap cleanup EXIT

hdiutil verify "$dmg"
mkdir "$work/mount" "$work/home"
hdiutil attach "$dmg" -nobrowse -readonly -mountpoint "$work/mount" > /dev/null
mounted=1
[ "$(readlink "$work/mount/Applications")" = /Applications ]
ditto "$work/mount/Aria.app" "$work/Aria.app"
hdiutil detach "$work/mount" > /dev/null
mounted=""

codesign --verify --deep --strict "$work/Aria.app"
[ "$(plutil -extract CFBundleShortVersionString raw "$work/Aria.app/Contents/Info.plist")" = "$version" ]
[ "$(lipo -archs "$work/Aria.app/Contents/MacOS/aria")" = arm64 ]

HOME="$work/home" "$work/Aria.app/Contents/MacOS/aria" > "$work/output" 2>&1 &
pid=$!
for _ in $(seq 60); do
  if grep -rqs first_frame "$work/home"; then
    sleep 3
    kill -0 "$pid"
    echo "OK: Aria $version from the .dmg showed its window"
    exit 0
  fi
  kill -0 "$pid" 2> /dev/null || break
  sleep 1
done
echo "Aria did not show its window"
cat "$work/output"
find "$work/home" -name '*log*' -type f -exec cat {} +
exit 1
