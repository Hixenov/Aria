#!/usr/bin/env bash
# Installs Aria from its archive with install.sh, in a home folder of its own, starts it, and
# removes it. Usage, as an ordinary user with DISPLAY set: test-archive.sh <tar.gz>
set -euo pipefail

archive="$(realpath "$1")"
tests="$(cd "$(dirname "$0")" && pwd)"
work="$(mktemp -d)"
# A space in the path: the menu entry must cope.
export HOME="$work/a home"
unset XDG_DATA_HOME XDG_CONFIG_HOME XDG_CACHE_HOME XDG_STATE_HOME
mkdir -p "$HOME/.local/bin"
tar -C "$work" -xzf "$archive"
cd "$work"/Aria-*

# Another program called aria is left alone, by installing and by removing.
echo other > "$HOME/.local/bin/aria"
if ./install.sh; then exit 1; fi
if ./install.sh --uninstall; then exit 1; fi
[ "$(cat "$HOME/.local/bin/aria")" = other ]
rm "$HOME/.local/bin/aria"

./install.sh
./install.sh # and over itself
entry="$HOME/.local/share/applications/aria.desktop"
grep -Fx "Exec=\"$HOME/.local/bin/aria\" %F" "$entry"
if command -v desktop-file-validate > /dev/null; then desktop-file-validate "$entry"; fi
"$tests/start-test.sh" "$HOME/.local/bin/aria"

./install.sh --uninstall
[ ! -e "$HOME/.local/bin/aria" ]
[ ! -e "$entry" ]
[ ! -e "$HOME/.local/share/icons/hicolor/256x256/apps/aria.png" ]
grep -rqs first_frame "$HOME" # Aria's own files stay
echo "OK: installed, started and removed"
