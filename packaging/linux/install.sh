#!/bin/sh
# Installs Aria for you alone, in ~/.local, with no administrator rights:
#   ./install.sh
# and removes it again (your music, settings and library stay):
#   ./install.sh --uninstall
set -eu

here=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
bin="$HOME/.local/bin"
data="${XDG_DATA_HOME:-$HOME/.local/share}"
entry="$data/applications/aria.desktop"
icon="$data/icons/hicolor/256x256/apps/aria.png"

stop() {
  echo "$1" >&2
  exit 1
}

# Whether the file is this Aria, and not another program of that name.
is_aria() {
  grep -q 'io\.github\.hixenov\.aria' "$1" 2> /dev/null
}

refresh_menu() {
  if command -v update-desktop-database > /dev/null 2>&1; then
    update-desktop-database "$data/applications" > /dev/null 2>&1 || true
  fi
}

[ "$(id -u)" -ne 0 ] || stop "Run this as yourself, without sudo: it installs Aria for you alone."
if [ -e "$bin/aria" ] && ! is_aria "$bin/aria"; then
  stop "$bin/aria is another program, so nothing was changed."
fi

case "${1:-}" in
  "") ;;
  --uninstall)
    [ -e "$bin/aria" ] || stop "Aria is not installed in $bin."
    rm -f -- "$bin/aria" "$entry" "$icon"
    refresh_menu
    echo "Aria is removed. Your music, settings and library are still there."
    exit 0
    ;;
  *) stop "Usage: ./install.sh [--uninstall]" ;;
esac

# Characters with a meaning of their own in a desktop entry.
case "$bin" in
  *[\"\`\$\\%]*) stop "Aria can't be added to the menu from $bin: run ./aria from here instead." ;;
esac

mkdir -p "$bin" "$data/applications" "${icon%/*}"
# Copied beside and moved over, so that an Aria that is running does not stop the update.
cp "$here/aria" "$bin/.aria.new"
chmod 755 "$bin/.aria.new"
mv -f "$bin/.aria.new" "$bin/aria"
cp "$here/aria.png" "$icon"
# The menu may not know ~/.local/bin, so the entry names the program in full.
while IFS= read -r line; do
  case "$line" in
    Exec=*) printf 'Exec="%s" %%F\n' "$bin/aria" ;;
    *) printf '%s\n' "$line" ;;
  esac
done < "$here/aria.desktop" > "$entry"
refresh_menu
echo "Aria is installed: look for it in your applications menu."
echo "To remove it: ./install.sh --uninstall"
