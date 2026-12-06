# Aria 0.6.4: installers for macOS and Linux

The owner said "Да, начать" (yes, start) on 2026-12-06. The design calls are Claude's (Phase 6).

## Why

Windows has an installer; macOS has a zip and Linux an archive whose files the user copies by
hand. 1.0 needs an ordinary way to install and remove Aria on each system.

## Approaches

- **macOS:** a `.dmg` with Aria.app and a link to Applications (picked: what Mac users expect,
  made with the system's `hdiutil`), a `.pkg` (asks for an administrator, no uninstall), or the
  zip as it was. The `.dmg` replaces the zip.
- **Linux:** a `.deb` for Debian, Ubuntu and their relatives, plus `install.sh` in the archive
  for the others, per user (picked: both need only tools the system has). AppImage needs a
  third-party tool inside the release build and FUSE on older systems; Flatpak needs a store and
  its sandbox gets in the way of the tray, hotkeys and the single-instance socket.

## Design

- `packaging/macos/make-dmg.sh`, `packaging/linux/make-packages.sh` build the files from a built
  `aria`; `test-dmg.sh`, `test-deb.sh` and `test-archive.sh` install them, start Aria, and pass
  when its log has the first frame of the window.
- `.github/workflows/packages.yml` builds and tests them, with read-only rights: on a push that
  changes packaging, by hand, and called by `release.yml`, which attaches the files only when
  every test passed.
- The `.deb` is `aria-player` (`/usr/bin/aria`), with no maintainer scripts. It is tested on
  Debian 12 and 13 and Ubuntu 22.04 and 24.04, with only the packages it asks for.
- `install.sh` puts Aria in `~/.local`, `install.sh --uninstall` removes it. It refuses root, and
  never replaces or removes an `aria` that is not this Aria. Settings and the library stay.
- `sign-release.ps1` expects five files. Aria's updater reads only the Windows installer's line.

## Not in this version

Apple or distribution signatures, Intel Macs, ARM Linux, `.rpm`, updates installed by Aria itself
on macOS and Linux. Wayland is not covered by the start tests (they use X11).
