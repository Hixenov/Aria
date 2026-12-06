# Getting started

## Install Aria

Download Aria from the [latest release](https://github.com/Hixenov/Aria/releases/latest).

| System | File | What to do |
|--------|------|------------|
| Windows 10 or 11 | `Aria-<version>-setup.exe` | Run it. It installs Aria for you alone, with no administrator rights, adds it to the Start menu and to "Open with" for audio files. |
| Windows 10 or 11 | `aria.exe` | The portable Aria: put it in any folder and run it. It never installs updates itself. |
| macOS 11 or later, Apple silicon | `Aria-<version>-macos-arm64.zip` | Unpack it and move `Aria.app` to Applications. The first time, open it with Control-click, Open. |
| Linux x86_64 | `Aria-<version>-linux-x86_64.tar.gz` | Unpack it and run `./aria`. |

The files have no code signature from Microsoft or Apple, so Windows SmartScreen may warn on
the first start ("More info", "Run anyway"), and macOS refuses the app until you open it with
Control-click, Open. The [README](../../README.md#download) has the details, including how to
add Aria to the Linux application menu.

## The first start

Aria opens on Home, which is empty until it knows where your music is. It may also ask "Keep
Aria up to date?": "Turn on" lets it ask GitHub once a day whether a new version is out, "Not
now" leaves it off. You can change this any time in Settings, Updates (see
[Updates and your data](updates-and-your-data.md)).

To add your music:

1. Open **Local Music** in the sidebar and click **Add folder**, or go to Settings, Library.
2. Choose the folder that holds your music. Aria reads it in the background; the page shows
   how many files it has looked at so far.
3. Double-click a track to play it.

Aria only reads your music. It never changes, moves or deletes your audio files.

## The window

```
+------------+------------------------------------------+-------------+
| Home       |                                          |  Queue      |
| Search     |                                          |  or         |
| Your       |            the page you chose            |  Lyrics     |
|  Library   |                                          |             |
| Liked Songs|                                          |  (the right |
| Playlists  |                                          |   panel)    |
| Albums     |                                          |             |
| Artists    |                                          |             |
| Local Music|                                          |             |
| Soundboard |                                          |             |
| Settings   |                                          |             |
+------------+------------------------------------------+-------------+
| cover  title     |<<  play  >>|  ---o-------  seek     volume, more  |
+----------------------------------------------------------------------+
```

- **The sidebar** on the left leads to the pages. Local Music, Liked Songs, Playlists and Home
  are your own music. Search, Your Library, Albums and Artists show your Spotify music once
  you have [connected Spotify](spotify.md).
- **The player bar** at the bottom plays, pauses, skips and seeks, and holds the buttons for
  the queue, lyrics, the sleep timer, Spotify devices, the mini-player and full screen (see
  [Playback](playback.md)).
- **The right panel** shows the queue or the lyrics. The Queue and Lyrics buttons in the player
  bar switch it, and Ctrl+Alt+R shows or hides it.

## Keyboard shortcuts

| Keys | What they do |
|------|--------------|
| Space | Play or pause (not while you type in a text field) |
| Ctrl+1 … Ctrl+8 | Home, Search, Your Library, Liked Songs, Playlists, Albums, Artists, Local Music |
| Ctrl+9 | Settings |
| Ctrl+0 | Soundboard |
| Alt+Left, Alt+Right | Back and forward between pages; the mouse's back and forward buttons do the same |
| Ctrl+Alt+R | Show or hide the right panel |
| F11 | Open or close the full-screen record |
| Esc | Leave the full-screen record |

On a Mac, use Command instead of Ctrl. The keyboard's media keys work too, also while Aria is
in the background (see [Aria on your desktop](desktop.md#media-keys)).
