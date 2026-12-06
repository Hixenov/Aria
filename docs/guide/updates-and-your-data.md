# Updates and your data

## Updates

Aria looks for new versions only if you allow it. On the first start it asks "Keep Aria up to
date?"; later, Settings, Updates has **Check for updates automatically** and a **Check for
updates** button. With checks on, Aria asks GitHub once a day for its newest release. GitHub sees
your computer's IP address; nothing else is sent.

What happens when there is a new version depends on your Aria:

- **The installed Windows Aria** downloads the new installer in the background, checks it, and
  shows **Restart to update** in the sidebar and in Settings, Updates. Nothing is installed
  until you click it; then Aria closes, installs the new version and starts it.
- **The portable `aria.exe`, macOS and Linux** say "Aria … is out" and offer **Open the release
  page**, where you download it yourself.

Before installing anything, Aria checks that the release's list of checksums is signed by the
project's release key and that the installer matches it, so a file someone slipped onto the
release page is never installed. A new release is "still being published" until it is signed;
Aria asks again an hour later. How to check a release by hand is in
[docs/signing.md](../signing.md).

If a check fails, Settings, Updates says why: no connection to GitHub, GitHub busy, a download
that didn't match its checksum or its signature, or a download that couldn't be saved on this
computer. Aria tries again later.

### Updating by hand

Install the new version over the old one: your library, playlists and settings are kept. A
library that a newer Aria has opened may not open in an older one, so copy your data folder (or
make a backup, below) before you try an older version.

## Backups

Settings, Library:

- **Back up…** asks for a place and writes a folder named "Aria backup" with the date. It holds
  your folders, the tracks' tags, favorites, playlists, history, sounds and settings, but no
  music and no covers: the files stay where they are, and the next scan reads the covers again.
- **Restore…** asks for such a folder. The restore happens when Aria starts again: close Aria
  and start it. The library you had before is kept beside it, named
  `library.db.before-restore`.

A backup made by a newer Aria can't be restored by an older one.

## Portable mode

To keep everything Aria stores beside the program, for example on a USB stick: make a folder
named `AriaData` beside `aria.exe`. Aria then keeps its settings, library, covers and logs in
there instead of in your user folders (a few things, such as the Spotify sign-in in the
system's keyring, stay with the system: [PRIVACY.md](../PRIVACY.md) lists them). The portable
Aria never installs updates itself.

## Where Aria keeps things

Settings, Advanced has **Open settings folder** and **Open log folder**. The exact folders on
each system, and everything Aria stores, are listed in [PRIVACY.md](../PRIVACY.md).

- **Reset settings** (Settings, Advanced) returns every setting to its default. Your library,
  favorites and playlists stay.
- **Log level** sets how much Aria writes in its log files; leave it at Info unless you are
  looking into a problem.

Uninstalling Aria on Windows removes the program only; settings, the library and logs stay. To
remove them too, delete the folders PRIVACY.md lists.
