#!/usr/bin/env bash
# Makes Aria's Linux files: Aria-<version>-linux-x86_64.tar.gz (with install.sh) and the .deb.
# Usage, on Debian or Ubuntu, from the repository:
#   packaging/linux/make-packages.sh <version> <aria binary> <output folder>
set -euo pipefail

version="$1"
binary="$2"
mkdir -p "$3"
out="$(cd "$3" && pwd)"
name="Aria-$version-linux-x86_64"

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
strip -o "$work/aria" "$binary"

# The archive.
dir="$work/$name"
install -d "$dir"
install -m 755 "$work/aria" packaging/linux/install.sh "$dir/"
install -m 644 packaging/linux/aria.desktop LICENSE-MIT LICENSE-APACHE THIRD_PARTY_NOTICES.md "$dir/"
install -m 644 assets/icon/aria-256.png "$dir/aria.png"
tar -C "$work" --owner=0 --group=0 -czf "$out/$name.tar.gz" "$name"

# The .deb.
root="$work/deb"
doc="$root/usr/share/doc/aria-player"
install -d "$root/DEBIAN" "$doc"
install -D -m 755 "$work/aria" "$root/usr/bin/aria"
install -D -m 644 packaging/linux/aria.desktop "$root/usr/share/applications/aria.desktop"
install -D -m 644 assets/icon/aria-256.png "$root/usr/share/icons/hicolor/256x256/apps/aria.png"
install -m 644 LICENSE-MIT LICENSE-APACHE THIRD_PARTY_NOTICES.md "$doc/"
{
  echo "Aria is licensed under MIT or Apache-2.0, at your choice: LICENSE-MIT and LICENSE-APACHE"
  echo "in this folder. THIRD_PARTY_NOTICES.md lists the software it contains."
} > "$doc/copyright"
chmod 644 "$doc/copyright"

# The libraries aria links to, with the versions it needs...
mkdir -p "$work/shlibs/debian"
printf 'Source: aria-player\n\nPackage: aria-player\nArchitecture: amd64\n' > "$work/shlibs/debian/control"
linked="$(cd "$work/shlibs" && dpkg-shlibdeps -O "$root/usr/bin/aria" | sed -n 's/^shlibs:Depends=//p')"
[ -n "$linked" ]
# ...and those it opens as it runs: the window (X11 or Wayland), the keyboard and OpenGL.
opened="libegl1, libgl1, libwayland-client0, libwayland-egl1, libx11-6, libx11-xcb1, libxcursor1, libxi6, libxkbcommon0, libxkbcommon-x11-0, libxrandr2"

cat > "$root/DEBIAN/control" <<CONTROL
Package: aria-player
Version: $version
Architecture: amd64
Maintainer: Hixenov <Hixenov@users.noreply.github.com>
Installed-Size: $(du -k -s "$root/usr" | cut -f1)
Depends: $linked, $opened
Recommends: xdg-desktop-portal, xdg-utils
Section: sound
Priority: optional
Homepage: https://github.com/Hixenov/Aria
Description: music player for your own files, with your Spotify library beside them
 Aria plays the music in your folders without changing the files, shows and
 controls your Spotify library, and has a soundboard for voice chats.
CONTROL
chmod 644 "$root/DEBIAN/control"
find "$root" -type d -exec chmod 755 {} +
# xz: every dpkg reads it, zstd only newer ones.
dpkg-deb --root-owner-group -Zxz --build "$root" "$out/$name.deb"
dpkg-deb --info "$out/$name.deb"
dpkg-deb --contents "$out/$name.deb"
