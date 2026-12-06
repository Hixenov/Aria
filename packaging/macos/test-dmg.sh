#!/usr/bin/env bash
# Installs Aria from its .dmg into a temporary folder and starts it, with a home folder of its own.
# With nothing playing it may then use at most 5 % of a processor core.
# Usage, on a Mac: packaging/macos/test-dmg.sh <version> <dmg>
set -euo pipefail

version="$1"
dmg="$2"

work="$(mktemp -d)"
pid=""
mounted=""
# The processor time Aria has used, in hundredths of a second (ps says minutes:seconds.hundredths).
used() {
  ps -o time= -p "$pid" | awk -F: '{ s = 0; for (i = 1; i <= NF; i++) s = s * 60 + $i; print int(s * 100 + 0.5) }'
}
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
    grep -rhs "startup stage" "$work/home"
    sleep 7
    before="$(used)"
    sleep 20
    idle=$(($(used) - before))
    echo "Idle for 20 s: $((idle * 10)) ms of processor time, $(ps -o rss= -p "$pid") KB of memory"
    # Once more: the first start also waits for macOS to check the new program.
    kill "$pid"
    sleep 3
    HOME="$work/home" "$work/Aria.app/Contents/MacOS/aria" > "$work/output" 2>&1 &
    pid=$!
    sleep 10
    kill -0 "$pid"
    echo "The second start:"
    grep -rhs first_frame "$work/home" | tail -n 1
    if [ "$idle" -gt 100 ]; then
      echo "Aria does not rest while nothing plays"
      exit 1
    fi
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
