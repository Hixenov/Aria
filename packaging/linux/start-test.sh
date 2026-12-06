#!/bin/sh
# Starts the given aria and passes once its log has the window's first frame.
# Usage, as an ordinary user with an empty home folder and DISPLAY set: start-test.sh <aria>
set -eu

"$1" > "$HOME/output" 2>&1 &
pid=$!
n=0
while [ "$n" -lt 60 ]; do
  if grep -rqs first_frame "$HOME/.local" "$HOME/.config" "$HOME/.cache"; then
    sleep 3
    kill -0 "$pid"
    if command -v xprop > /dev/null; then
      # The menu entry must name the window's class, or the window gets no icon of its own.
      class=$(sed -n 's/^StartupWMClass=//p' "$(dirname "$0")/aria.desktop")
      xprop -name Aria WM_CLASS
      xprop -name Aria WM_CLASS | grep -q "\"$class\""
    fi
    kill "$pid"
    echo "OK: $1 showed its window"
    exit 0
  fi
  kill -0 "$pid" 2> /dev/null || break
  n=$((n + 1))
  sleep 1
done
echo "$1 did not show its window"
cat "$HOME/output"
find "$HOME/.local" "$HOME/.config" "$HOME/.cache" -name '*log*' -type f -exec cat {} + 2> /dev/null
exit 1
