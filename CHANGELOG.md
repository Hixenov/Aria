# Changelog

All notable changes to this project are documented here. The format is based on
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [Unreleased]

## [0.6.5] - 2026-12-06 (performance)

Everything was measured again, with a library of 50,000 tracks; the numbers are in the README. Checked with automated tests only.

### Changed

- **New music is read about three times faster where opening a file is slow**, as when an antivirus checks each new file first: Aria now reads the tags of four files at a time. 10,000 new files took 24 s instead of 75 s on a computer where the antivirus takes 7 ms for each.

### Added

- Automated checks that Aria draws nothing by itself while nothing plays, on every page for your own music, in Settings and in full screen, and that the built macOS and Linux programs then use next to no processor time.

### Fixed

- While Aria reads new music, each progress update counts, and adds to your library, every file Aria has looked at before it. With the faster reading above, up to seven new files could otherwise wait for the next update.

## [0.6.4] - 2026-12-06 (installers for macOS and Linux)

Every macOS and Linux file is now installed on a clean system and started there before it is attached to a release. Not yet tried by hand; see `docs/testing/0.6.4-manual-check.md`.

### Added

- **A `.deb` package** for Debian 12, Ubuntu 22.04 and later (x86_64): `sudo apt install ./Aria-0.6.4-linux-x86_64.deb`, and `sudo apt remove aria-player` to remove it.
- **`install.sh` in the Linux archive** installs Aria for you alone, without administrator rights, and adds it to the applications menu; `./install.sh --uninstall` removes it. It never replaces another program called `aria`.

### Changed

- **macOS: a `.dmg` instead of a zip.** Open it and drag Aria to Applications.

### Fixed

- On Linux, Aria's menu entry now names its window's class (`Aria`, not `aria`), so the desktop can match the window to the entry and its icon.
- The guide and the README now say how to allow Aria on macOS 15 and later, where Control-click, Open no longer works.

## [0.6.3] - 2026-12-06 (user guide in Russian)

Checked with automated tests only; see `docs/testing/0.6.3-manual-check.md`.

### Added

- **The user guide in Russian**, in `docs/guide/ru/`: every page of the English guide, with every control named as the Russian Aria names it. With Aria in Russian, Settings, About opens the Russian guide; in English and Armenian, the English one. The two guides link to each other, and an automated test now also checks that every link between the pages points at a heading that is there.

## [0.6.2] - 2026-12-06 (user guide)

The first update that an installed Aria (0.6.1) checks against a signed release. Checked with automated tests only; see `docs/testing/0.6.2-manual-check.md`.

### Added

- **A user guide**, in `docs/guide/`: one page for each thing you do with Aria, from installing it and adding your music to Spotify, the soundboard in a voice chat, updates and backups, and what to do when something doesn't work. Every control is named as Aria names it in English. Settings, About links to the guide of the installed version.

## [0.6.1] - 2026-12-03 (signed updates)

Checked with automated tests only; the signature of this release is checked with `ssh-keygen -Y verify` once the owner has signed it. See `docs/testing/0.6.1-manual-check.md`.

### Security

- **Updates are signed.** The installed Windows Aria now installs an update itself only if the release's `SHA256SUMS.txt` is signed (`SHA256SUMS.txt.sig`, an OpenSSH Ed25519 signature) by one of the project's release keys, which are built into Aria and kept offline by the owner. The signed checksums must name exactly one installer, this release's, so a signed file cannot be reused for another release. Someone who gets upload access to the GitHub releases can no longer make Aria install their file, as long as the owner signs only what the signing script has checked. A release not signed yet is "still being published" until it is; a wrong signature is refused and nothing is downloaded. An installer downloaded by an earlier Aria, checked without a signature, is deleted instead of offered. Protects updates from 0.6.1 on; see `docs/signing.md`, which also shows how to check any release by hand.

## [0.6.0] - 2026-12-01 (hardening)

The first release of Phase 6 (the way to 1.0): a security and robustness pass over everything Aria reads from outside, its files, the network and other programs on the computer. Checked with automated tests only. See `docs/testing/0.6.0-manual-check.md`.

### Security

- **Lyrics can no longer exhaust memory.** A lyrics text that shows one line at thousands of times (in a `.lrc` file, a track's tags, or an entry anyone can publish on LRCLIB) could make Aria allocate until it was killed. A line is now shown at no more than 64 times, and lyrics hold at most 5,000 lines and 2 MiB of text; a text full of `<` no longer takes seconds to read.
- **A broken audio file can no longer stop playback.** A panic inside a demuxer or codec, which a damaged or crafted file can trigger, ended Aria's audio thread until a restart. It now counts as a track that cannot be played, and the next one plays.
- **The Spotify player page's key no longer shows on a command line.** Aria gave Edge or Chrome the page's address, key included, as an argument, which other users of the same computer can read on Linux and macOS. Aria's player window is now given a small start page, written in the player's own profile and readable only by you, which leads it on. (Without Edge or Chrome, the player still opens in your default browser from its address, as before.)
- **Other users can no longer call the running Aria** on Linux and macOS: its single-instance socket answers only callers running as the same user as Aria, and a second copy sends its files only to an Aria run by the same user. Callers are answered side by side, up to 8 at once, so a caller that connects and says nothing no longer holds up "Open with" for everyone after it; on Linux and macOS it is also let go after 2 seconds.
- **Local connections that trickle in are let go.** The Spotify sign-in callback and the player page give a request 3 seconds to arrive; a sender dribbling bytes could hold sign-in up for hours.
- **A restored library backup is trusted less.** A backup holding triggers or views is refused, artwork ids that are not hashes are ignored (they became part of a file's path), and SQLite's `trusted_schema` is off.
- Overflow on absurd numbers from outside: a Spotify token's lifetime is not believed past a day, and an MP4 file's atom sizes are added with checks.
- An imported playlist file larger than 16 MiB is refused without reading it.
- File paths (which name your user folder) are no longer written in warnings and errors in the log, only at debug level, as PRIVACY.md says.

### Added

- Tests that feed thousands of broken versions of real input to every parser of outside data (lyrics, playlists, lyric files in any encoding, checksum lists, release tags, Winamp skins, `settings.toml`): none may panic, and what comes out stays in range.

### Changed

- Version 0.6.0.

## [0.5.9] - 2026-11-30 (Winamp skin colours)

Checked with automated tests only: no real skin has been imported by hand yet. See `docs/testing/0.5.9-manual-check.md`.

### Added

- **Colours from a Winamp skin** (Settings, Appearance, "Colour scheme", "Import a Winamp skin…"). Choose a classic skin (`.wsz`, or the same zipped as `.zip`) and Aria makes a colour scheme of your own from its playlist colours (`pledit.txt`) and its visualizer colours (`viscolor.txt`), named after the file, and switches to it. Edit it as any of your own schemes.
  - The text is made readable whatever the skin chose: Aria picks white or black text if the skin's would read badly, and moves a mid-grey background toward black or white until everything reads well. The accent is the most colourful of the skin's colours that stands out from the background. The same colours serve the dark and the light theme.
  - Only those two text files are read; the skin's pictures are not used, and nothing from the file is kept but the colours.

### Fixed

- **Spotify's "wait" is respected everywhere.** When Spotify asks Aria to wait (it limits how often an app may ask), Aria now sends it nothing at all until the wait is over: no searches, no controls, no library, no device lists, no token for Aria's player window and no sign-in. Before, only the "what is playing" check waited, so the rest kept asking, hundreds of times. A long wait is kept on disk and outlasts a restart, connecting says how long is left in hours and minutes instead of opening a sign-in that would fail, and the stored sign-in is kept for when the wait is over. Signing out does not end the wait, and a kept wait longer than any Spotify asks for (a clock that was ahead, a broken file) is dropped.

### Changed

- Aria asks Spotify what is playing every 5 seconds while the bar shows Spotify (was 2) and every 30 seconds otherwise (was 15), to stay well inside Spotify's limits. The bar's clock runs on between answers.
- Version 0.5.9.

## [0.5.8] - 2026-11-30 (crossfade)

Checked with automated tests only: nobody has listened to it yet. See `docs/testing/0.5.8-manual-check.md`.

### Added

- **Crossfade** (Settings, Playback, "Crossfade": off, or 1 to 12 seconds; off by default). Each track fades out under the next one, which fades in, on equal-power curves, meant to keep the level about even through the change (not yet checked by ear). The player shows the next track from where the fade begins. For your own music only: Spotify plays as Spotify does.
  - It fades only when the track before lasts at least three fades and the next at least two, and both say how long they are; otherwise they join as before (gapless, or not). A next track chosen too late in the track before also joins without a fade. In exclusive mode, a next track at another sample rate is meant to join as before (not yet tried on a real device).
  - If the next track turns out shorter than it said, the track before still fades out whole.
  - Skipping, or playing another track, cuts straight to it, as before. A seek, a change of output device or of exclusive mode during the fade drops the rest of the track before.

### Changed

- Version 0.5.8. A new setting, `crossfade_secs` (0, off, by default), and a new engine command, `SetCrossfade`.

## [0.5.7] - 2026-11-30 (customization)

Asked for by the user. Checked with automated tests only: nobody has looked at any of it on a real screen yet. See `docs/testing/0.5.7-manual-check.md`.

### Added

- **Settings by category.** The Settings page lists General, Appearance, Playback, Equalizer, Lyrics, Library, Soundboard, Spotify, Updates, Advanced and About in a column beside the page (or above it, on a narrow window) and shows one category at a time.
- **Colour schemes of your own** (Settings, Appearance, "Colour scheme", then "New scheme…"). Up to 20, each with a name and every colour of the dark and of the light theme: the background, the surfaces, the borders, the text, the muted text, the accent and the danger colour. A new one starts from the colours shown; "Start from" copies a ready-made scheme's; Aria warns when text would be hard to read. "Delete scheme" goes back to Teal when the last one goes. A scheme of your own has its own accent: the accent rows apply to the ready-made schemes.
- **The interface size**, 80 % to 150 % (Settings, Appearance). It applies when you let go of the slider.
- **A background picture** (Settings, Appearance, "Background picture"): PNG, JPEG or BMP, behind every page, veiled by the scheme's background so the text stays readable ("Dim", 0 to 95 %), and, if you like, behind the full-screen record too. Aria keeps its own copy, so the picture stays when the original moves.
- **Vinyls of your own** (Settings, Appearance, "Record", in the "Record finish" menu, "New vinyl…"). Up to 20, each with a name and a style: one colour, splatter or marble in three colours of your choice (with a preview), or a picture of your own cut to a disc around the label. The finish menu also chooses Aria's own finishes, and the full-screen finish panel has your chosen vinyl beside them. A picture that cannot be read leaves the record black.

### Changed

- Version 0.5.7. New settings: `user_schemes` and `user_scheme`, `ui_scale`, `background`, `background_dim` and `background_full_screen`, `user_vinyls` and `user_vinyl`, a `custom` scheme and a `custom` vinyl finish. A scheme or vinyl of your own that is gone falls back to Teal or black, and one that cannot be read is dropped alone, the others kept.
- The theme, the colour scheme, the accents and the visualizer moved to Settings, Appearance; LRCLIB lyrics to Settings, Lyrics.

## [0.5.6] - 2026-11-30 (the tray window)

Asked for by the user. Checked with automated tests only: nobody has right-clicked the real tray icon yet. See `docs/testing/0.5.6-manual-check.md`.

### Added

- **The tray window** (Windows). A right click on Aria's tray icon opens a small window over it instead of the plain menu: the cover, the title and the artist, the volume, previous / play-pause / next with the seek bar, and "Open Aria", "Mini player" and "Quit". It follows the colour scheme, works while Aria is minimized or waits in the tray, opens over the icon on the taskbar's own monitor (whatever its scaling, and whatever side of the screen the taskbar is on), and closes when you click elsewhere or press Esc. A left click still shows or hides Aria.
  - It works for Spotify too: the controls act on whatever the player bar shows.

### Changed

- Version 0.5.6.
- On Windows the tray icon has no menu any more: its window has all the menu had. On macOS and Linux the menu stays as it was.

## [0.5.5] - 2026-11-29 (queue: play now, shuffle)

Checked with automated tests only; nobody has tried it in the real window yet. See `docs/testing/0.5.5-manual-check.md`.

### Added

- **Play a queued track now.** A double click on any upcoming track in the queue (the right panel) plays it at once. One of your own queued tracks leaves the queue and the rest of them stay ahead; a track from the list skips the list's tracks before it. Previous goes back to the track you jumped from. Screen readers reach it as "Play … now". It takes the player bar back from Spotify, which pauses, as starting any local track does; and if the queue moved between your click and its turn, nothing plays rather than the wrong track.
- **Shuffle the queue.** "Shuffle", beside "Clear" over your own queued tracks, puts them in a random order. The list's own order (and its shuffle setting) is not touched.

### Changed

- Version 0.5.5. Two new backend commands, `ShuffleQueue` and `JumpInQueue`.

## [0.5.4] - 2026-11-29 (colour schemes)

Checked with automated tests only: every scheme's colours are measured against the WCAG AA contrast rules, in dark and light. Nobody has looked at them on a real screen yet. See `docs/testing/0.5.4-manual-check.md`.

### Added

- **Colour schemes** (Settings, General, "Colour scheme"): Teal (Aria's own, as before), Midnight, Forest, Sunset, Rose and Graphite. Each has a dark and a light palette, and the theme switch (dark, light, system) chooses between them as before. The menu shows a dot of each scheme's accent beside its name, and the full-screen record takes the scheme's background.
  - Your own accent colours, if you set any, still apply on top of whichever scheme you choose; the accent rows' defaults follow the scheme.

### Changed

- Version 0.5.4. A new setting, `scheme` (Teal by default, so nothing changes until you choose another).

## [0.5.3] - 2026-11-29 (lyrics in full screen)

Asked for by the user. Checked with automated tests only; nobody has watched it on a real screen yet. See `docs/testing/0.5.3-manual-check.md`.

### Added

- **Lyrics in the full-screen record.** Beside the record, the synced lines glide up as the music plays: the current line large and lit in the middle, the ones before and after fading out. A click on a line plays from there. Plain lyrics scroll, and the column says when it is looking, when nothing was found, when a track is instrumental, or offers LRCLIB just as the right panel does.
  - The lyrics button among the full-screen controls (top right, beside the record's colours) hides or shows them, and Aria remembers it.
  - They come from the same places as the right panel's lyrics: the track's `.lrc` file, its tags, then LRCLIB only once you allow it.
  - Long lines wrap rather than being cut; lyrics from LRCLIB say so under the column; a Spotify track's lines follow Spotify's position.
  - On a window too narrow for a column beside the record, they don't show, and the button is not there.

### Changed

- Version 0.5.3. A new setting, `vinyl_lyrics` (on by default).

## [0.5.2] - 2026-11-29 (visualizer)

Checked with automated tests only (the spectrum is measured on test tones, and the engine test checks the music reaches the visualizer); nobody has watched it yet. See `docs/testing/0.5.2-manual-check.md`.

### Added

- **A visualizer** in the full-screen record: 48 bars along the bottom move with the music Aria plays, from 40 Hz to 16 kHz, spaced by pitch. They jump with the music and fall back slowly, and settle to nothing when the music stops.
  - It shows what you hear after the equalizer, whatever the volume.
  - "Visualizer in full screen" (Settings, General, on by default) turns it off.

### Changed

- Version 0.5.2. A new setting, `visualizer`.
- The music's input keeps its latest 2048 samples for the visualizer, written on the audio thread without waiting or allocating.

### Limits

- Spotify plays in its own player, so its music has no bars.
- The bars are drawn only in the full-screen record, not in the main window or the mini-player.

## [0.5.1] - 2026-11-29 (equalizer)

Checked with automated tests only (the filters are measured on test tones, and the engine test hears the change), not by ear. See `docs/testing/0.5.1-manual-check.md`.

### Added

- **An equalizer** (Settings, a new Equalizer card, off by default) for Aria's own playback: ten bands from 31 Hz to 16 kHz and a preamp, each from −12 to +12 dB, with presets (Flat, Bass boost, Treble boost, Vocal, Rock, Pop, Jazz, Classical, Electronic) and Reset. A change is heard within one audio buffer, without a click.
  - Each preset lowers the preamp by its largest boost and 1.5 dB more, so it rarely clips.
  - A change glides in over 10 ms; after a seek the filters start fresh, so nothing rings over from before it.
  - Off, or with every slider at 0 dB, the music passes untouched, bit for bit; the "bit-perfect" path in exclusive mode stays so.
  - Only the music: the soundboard, the microphone and the copy of the music sent to a call are not equalized.

### Changed

- Version 0.5.1. A new setting, `equalizer` (on, ten bands, preamp).

### Limits

- Spotify plays in its own player, so the equalizer doesn't reach it.
- Outputs with more than 8 channels play without it.

## [0.5.0] - 2026-11-29 (lyrics)

Phase 5 begins. Checked with automated tests only: LRCLIB is tested against a local fake server, never the real one, and nobody has read lyrics in the real window yet. See `docs/testing/0.5.0-manual-check.md`.

### Added

- **Lyrics.** The player bar's lyrics button, disabled since Phase 1, now opens the right panel on the lyrics of what plays; the queue button goes back to the queue.
  - Synced lyrics (LRC time tags) light the current line and keep it in view; a click on a line plays from there, for local tracks and Spotify alike.
  - Plain lyrics scroll as text, and can be selected and copied.
  - It also says when nothing was found, when a track is instrumental, and when LRCLIB couldn't be reached, with a button to try again.
- **Where lyrics come from, in order:** a `.lrc` file beside the track (`Song.lrc` for `Song.flac`), the lyrics in the track's tags, and then LRCLIB (lrclib.net), a free public lyrics database. LRCLIB is asked only once you allow it.
- **"Look up lyrics online"** (Settings, General, off by default). While it is off, a track without lyrics of its own offers one button, "Look up on LRCLIB", which says what is sent: the title, the artist, the album and the length. Turning it on is the same as that button.
- LRCLIB's answers are kept in Aria's cache folder (`lyrics/`), so a track is asked about once; "not found" is asked again after a week.
- `.lrc` files in UTF-16, Windows-1251 (Cyrillic) or Windows-1252 are read as well as UTF-8.
- Nothing is looked up while Aria is minimized or in the tray.

### Changed

- Version 0.5.0. A new setting, `lyrics_online`.
- A new crate, `aria-lyrics`: the LRC reader and the LRCLIB client. No new third-party dependency.

### Limits

- Lyrics show in the right panel only, not in the mini-player or the full-screen record.
- Word-by-word timings in LRC files are dropped; ID3 `SYLT` synced lyrics are not read (an LRC text in an ordinary lyrics tag is).
- Spotify tracks get lyrics from LRCLIB only.

## [0.4.4] - 2026-11-29 (track-change notifications)

The last part of Phase 4. Checked with automated tests only: no notification has been seen on a real desktop yet. See `docs/testing/0.4.4-manual-check.md`.

### Added

- **"Notify when the track changes"** (Settings, General, on by default). When a new track starts while Aria is in the background (hidden in the tray, minimized, or behind another window, and the mini-player closed), the system shows a silent notification with the title, the artist and the album, and the cover when it is a local file.
  - It waits until the new track has played for 1.5 seconds, so skipping through tracks shows only the one you stop at. The track already there when Aria starts, a pause and resume, and the same track again are not told.
  - On Windows and Linux a new notification replaces the last one. On Windows a click on it brings Aria's window back.
  - Works for local files and for Spotify while the player bar shows Spotify.

### Changed

- Version 0.4.4. A new setting, `notify_track_change`.
- On Windows, Aria registers its name and icon for notifications under `HKEY_CURRENT_USER\Software\Classes\AppUserModelId\io.github.hixenov.aria` at the first notification of each run, and writes its icon as `notification-icon.png` into its cache folder. Uninstalling removes that key; a portable Aria leaves it.
- While Aria is minimized or in the tray, it asks Spotify what plays every 15 seconds for the notifications too, not only for the system media controls.
- New dependencies: on Windows the `windows` crate's notification parts (0.62, already used to build Aria); on Linux `notify-rust` 4.18 (MIT OR Apache-2.0); on macOS `mac-notification-sys` 0.6 (MIT OR Apache-2.0).

### Limits

- No cover for Spotify tracks: Windows can't show a web image in a notification from a program without a package.
- macOS keeps every notification instead of replacing the last one, and a click there or on Linux does what the system does by default. On macOS notifications only come from `Aria.app`, never from the bare program.
- A Spotify track changed elsewhere (on a phone) while Aria is minimized is told up to 15 seconds late.

## [0.4.3] - 2026-11-27 (start with the system)

The third part of Phase 4. Checked with automated tests only. The startup entries are tested in temporary folders and under a throwaway registry key, never in the real ones, and nobody has logged in with Aria registered yet. See `docs/testing/0.4.3-manual-check.md`.

### Added

- **"Start with the system"** (Settings, General, off by default). When it is on, Aria starts when you log in and waits in the tray, playing nothing until you ask. Where it can't wait in the tray (no tray icon, Wayland), its window starts minimized instead.
  - On Windows this is the value `Aria` in your user's startup list (the one Task Manager's Startup tab shows).
  - On macOS it is the launch agent `~/Library/LaunchAgents/io.github.hixenov.aria.plist`.
  - On Linux it is `~/.config/autostart/io.github.hixenov.aria.desktop`.
- Aria checks its entry at every start, so it follows a portable Aria that moved. Turning the switch off removes the entry. Only an entry that starts Aria with `--autostart` is removed, whichever copy of Aria wrote it, and nothing under another name is touched.

### Changed

- Version 0.4.3. A new setting, `start_with_system`, and a new launch argument, `--autostart`, which is never taken for a file to open.
- A login start while Aria already runs quits without showing the running window.
- Uninstalling on Windows removes the startup value of the user who uninstalls.
- New dependency on Windows: `winreg` 0.56 (MIT), already used to build Aria.

### Limits

- At login the window may flash for a moment before it goes to the tray: eframe shows every window once its first frame is drawn.
- If you disable Aria in Task Manager's Startup tab, Windows keeps it disabled, even after the switch in Aria is turned off and on again. Enable it there.
- Two copies of Aria (say an installed one and a portable one) share the one entry; the last one started with the switch on decides which copy starts at login.

## [0.4.2] - 2026-11-26 (the tray)

The second part of Phase 4. Checked with automated tests against a stand-in for the tray only: nobody has clicked Aria's tray icon yet, on any system. See `docs/testing/0.4.2-manual-check.md`.

### Added

- **A tray icon.** While Aria runs, its icon is in Windows' notification area, macOS's menu bar, or the Linux desktop's tray.
  - Hovering shows what plays.
  - A left click shows or hides Aria. On macOS a click opens the menu.
  - The menu has Show/Hide Aria, Play/Pause, Next, Previous and Quit Aria, in Aria's language.
- **"Minimize to tray" works.** It has been in Settings, General since the first version, doing nothing. Minimizing now hides Aria off the taskbar and Alt+Tab, and the tray brings it back.
- **"Close to tray"** (Settings, General, off by default). The window's close button hides Aria to the tray and the music keeps playing. "Quit Aria" in the tray's menu, and "Restart to update", still quit.

### Changed

- Version 0.4.2. A new setting, `close_to_tray`.
- While Aria sits in the tray it counts as not shown, as when minimized: it stops asking Spotify for updates, apart from the occasional question that keeps the system's media controls current.
- Starting Aria again brings a hidden Aria back, as it already did for a minimized one.
- New dependency: `tray-icon` 0.26.1 (MIT or Apache-2.0) with `muda` for the menu. On Linux it uses `ksni` (Unlicense; StatusNotifierItem over D-Bus, without GTK).

### Limits

- On Wayland a window can't be hidden: there "Minimize to tray" and "Close to tray" do nothing, and a click on the tray icon minimizes Aria instead of hiding it.
- On a Linux desktop that shows no tray icons (GNOME on X11 without an extension), the icon can't be seen. Hiding Aria there leaves it running out of sight, and starting Aria again brings it back.
- A double click on the icon on Windows counts as one click.
- macOS and Linux are built and tested in CI, but nobody has tried them.

## [0.4.1] - 2026-11-26 (update check fix)

The first real check by 0.3.5, against 0.4.0, failed with "GitHub's answer didn't make sense". GitHub's API allows 60 questions an hour per IP address, something else on the same network had used them up, and Aria showed GitHub's refusal as an answer that made no sense. Checked with automated tests against a local fake GitHub, and once by hand against the real one (see `docs/testing/0.4.1-manual-check.md`).

### Fixed

- **The update check no longer uses GitHub's API.** Aria reads where `github.com/Hixenov/Aria/releases/latest` redirects to, and takes the release's `SHA256SUMS.txt` and installer from its download links, as before. Neither has the API's limit of 60 an hour.
- **A refusal is called what it is.** When GitHub refuses for now (403 or 429), Settings, Updates says "GitHub is busy right now, try again later", and automatic checks try again an hour later.

### Changed

- Version 0.4.1. The installer's size now comes with the download itself; the checksum check before keeping it and before starting it is unchanged.
- `aria-update` no longer depends on `serde` or `serde_json`.

## [0.4.0] - 2026-11-26 (media keys)

The first part of Phase 4, the desktop experience. Checked with automated tests on Windows against a stand-in for the system's media controls only: nobody has pressed a media key or opened the volume pop-up with Aria yet. See `docs/testing/0.4.0-manual-check.md`.

### Added

- **Media keys control Aria**, also while it is minimized or in the background: the keyboard's play/pause, next and previous keys, a headset's buttons, and the system's media panel. They do what the player bar's buttons do, for local tracks and for Spotify while the bar shows Spotify.
- **The system shows what plays.** On Windows, Aria appears in the volume pop-up and on the lock screen with the cover, title, artist and album, and a seek bar that can be dragged. macOS's Now Playing and Linux's media controls (MPRIS) get the same; on Linux the system's volume control also sets Aria's volume, and "Raise" brings its window forward.
- Settings, General: "Show in the system's media controls" (on by default) turns it all off.

### Changed

- Version 0.4.0. A new setting, `media_controls`.
- New dependency: `souvlaki` (MIT), for Windows' System Media Transport Controls, macOS's Now Playing and MPRIS on Linux.

### Limits

- With the Spotify desktop app open too, Windows sends the media keys to whichever player was used last.
- macOS and Linux are built and tested in CI, but nobody has tried them.

## [0.3.5] - 2026-11-25 (update checker)

Checked with automated tests on Windows against a local fake GitHub only. Aria has not yet updated itself from a real release: the first time it can is from 0.3.5 to the next version. See `docs/testing/0.3.5-manual-check.md`.

### Added

- **Aria looks for new versions, once you agree.** The first start asks "Keep Aria up to date?" ("Turn on" or "Not now"); nothing is checked until you say yes. Settings, Updates has "Check for updates automatically", "Check for updates" (one check, whenever you click it) and the status: up to date, downloading with its percentage, ready, a new version is out, or why a check failed.
- **Restart to update.** With checks on, the installed Windows Aria downloads a newer release's installer, checks it against the release's `SHA256SUMS.txt`, and shows "Restart to update" in the sidebar and in Settings. A click checks the installer again, closes Aria, runs the installer and starts the new Aria. Nothing installs by itself.
- A portable Aria, the loose `aria.exe`, macOS and Linux show "Aria <version> is out" with a button that opens the release page; they download nothing.

### Changed

- Version 0.3.5. Two new settings, `update_checks` and `update_checked_at`; older settings files read as "not asked yet".
- "Check for updates" asks GitHub instead of opening the releases page.
- The installer starts Aria after a silent install when it is given `/RELAUNCH=1` (only "Restart to update" does that).
- Privacy: with update checks on, Aria asks GitHub once a day; the User-Agent is `Aria`, with no version. See `docs/PRIVACY.md`, "Updates".

## [0.3.4] - 2026-11-24 (Spotify likes and playlists)

Checked with automated tests on Windows against a local fake Spotify only. Nobody has liked a track or changed a playlist on a real Spotify account from Aria yet. See `docs/testing/0.3.4-manual-check.md`.

### Added

- **A heart on Spotify tracks.** Every Spotify track row (Your Library, Search, an opened playlist) and the player bar, while a Spotify track plays, has a heart: it saves the track to your Liked Songs or removes it. The heart and Liked Songs change at once; if Spotify refuses, they change back and Aria says why.
- **Right-click a Spotify track:** "Add to Liked Songs" or "Remove from Liked Songs", and "Add to playlist", with the playlists you own or collaborate on, then "New playlist…", which asks for a name, creates a private playlist with the track in it and lists it first.
- **Your own playlists open.** On Your Library, clicking a playlist you own or collaborate on opens it: Back, its name, Play, and its tracks. A track there plays the playlist from that track; right-click offers "Remove from this playlist" (Spotify removes every copy of the track from it). Playlists you only follow still play when clicked; Spotify doesn't show what's in them.

### Changed

- Version 0.3.4. No settings or database change.
- Aria asks Spotify for three more permissions: `user-library-modify` (Liked Songs), `playlist-modify-public` and `playlist-modify-private` (your playlists). A session connected before 0.3.4 lacks them: the hearts and the edit items are greyed out and Settings, Spotify shows Reconnect.
- Uses Spotify's 2026 endpoints for these: `/me/library` for Liked Songs and `/playlists/{id}/items` for a playlist's tracks.

### Limits

- Not renaming, reordering or deleting playlists, and not liking albums, artists or playlists.
- Adding a track that is already in a playlist adds it again (Spotify allows that).

## [0.3.3] - 2026-11-24 (Spotify plays in Aria)

Checked with 1377 automated tests on Windows, and the player page served by Aria in a browser (its texts, session, Spotify's player loading and its messages back). Nobody has played Spotify in Aria's window yet: that needs Edge or Chrome, a Premium account and the "Web Playback SDK" ticked for Aria's app in Spotify's developer dashboard. See `docs/testing/0.3.3-manual-check.md`.

### Added

- **Spotify plays in Aria, without the Spotify app.** With no Spotify device open, pressing play on a Spotify item opens a small Edge or Chrome window of Aria's own (no tabs, no address bar, a browser profile of its own, so your browser and its tabs are untouched). It runs Spotify's own Web Playback SDK, shows up in Spotify as the device "Aria", and the music starts there with no click. The player bar, the mini-player and the full-screen record control it like any Spotify device. You can minimize the window; Aria closes it when it quits or Spotify is disconnected; closed by hand, the next play opens it again. Needs Spotify Premium.
- Settings, Spotify: "Play in Aria" (on by default), and "Aria (this computer)" in the device choice of Settings and of the player bar. Choosing it plays there from the next play on.
- A session connected before 0.3.3 lacks the permission Spotify's player needs: playing in Aria then asks to reconnect once, and Settings shows a Reconnect button.
- Without Edge or Chrome (Chromium on Linux), the same page opens in a tab of your browser, with a Start button to click.

### Changed

- Version 0.3.3. `settings.toml` gains `spotify_play_in_aria`; `spotify_device` may be `aria`. No database change.
- Aria asks Spotify for two more permissions: `streaming` (for Spotify's player in Aria's window) and `user-read-email` (Spotify's player requires it; Aria never reads the address).

### Limits

- Spotify's sound comes from the browser and goes to the system's default output: Aria's output device, exclusive mode, volume levelling, the soundboard and the voice-chat sharing don't apply to it. Aria itself still decodes, captures and stores no Spotify audio.
- The window must stay open while you listen (minimized is fine).
- macOS and Linux: built, but not tried by anyone; Chromium builds of Linux distributions often lack the copy-protection part Spotify needs, and then the window says so.

## [0.3.2] - 2026-11-24 (the mini-player)

Checked with 1322 automated tests on Windows. The mini-player has been drawn only in a simulated window; nobody has opened it as a real second window yet. See `docs/testing/0.3.2-manual-check.md`.

### Added

- **Mini-player.** A new button in the player bar, beside the full-screen one, opens a small window of its own that stays above other windows: the cover fills it, and with the mouse over it the title and artists, previous, play and pause, next and the seek bar show over the cover, with "Back to Aria", a pin for keeping it on top, and close. Drag it anywhere to move it and its bottom-right corner to resize it (200 to 640 points either way). It works for local tracks and for Spotify, and keeps updating while the main window is minimized. Space plays and pauses while it has the focus. Closing it never closes Aria; closing Aria closes it. It and the full-screen record are not open together.
- Its place, size and the pin are kept in `settings.toml` (`[mini_player]`). A place that is no longer on any screen (a monitor unplugged) is not used. It starts closed each time Aria starts.

### Changed

- Version 0.3.2. `settings.toml` gains `vinyl_rpm` and `[mini_player]`; no database change.
- While the mini-player is open, Spotify is still asked what is playing when the main window is minimized, and the large cover is kept while either the mini-player or the full-screen record shows it.
- The full-screen record turns at 20 rpm by default, and a speed slider in its palette panel chooses from 10 to 78 rpm, with marks at 10, 20, 33⅓, 45 and 78 that it snaps to. The speed is kept in `settings.toml` (`vinyl_rpm`) when the slider is let go.
- In the full-screen record the volume sits in the middle of the control strip's height, level with the transport, no longer near its top.

### Limits

- On Linux with Wayland the system decides where the mini-player goes and may not keep it on top; with some compositors it stops updating while the main window is minimized, until the main window is shown again.
- On macOS the corner does not resize the mini-player (winit cannot start a resize there); it opens at its saved size.
- Screen readers reach the mini-player's title only, not its buttons (eframe's accessibility covers the main window); everything it does is also in the main window.

## [0.3.1] - 2026-11-23 (the full-screen record)

Checked with 1291 automated tests on Windows and in CI on Linux and macOS. The mode has not been looked at in a real window or tried by hand yet; see `docs/testing/0.3.1-manual-check.md`.

### Added

- **Full-screen record.** A new button at the right of the player bar, and F11, fill the screen with what is playing. A record turns at 33⅓ rpm while the music plays, speeds up in about half a second and slows to a stop on pause; the tonearm swings onto the record and back off. On a wide screen the record comes half out of its sleeve, which shows the cover; on a narrow or tall window the record is alone. The title and the artists are at the bottom left, and the player bar's own controls (play and pause, next, previous, seek, volume, shuffle and repeat) along the bottom fade after 3 seconds without moving the mouse. It works for local tracks and for Spotify. Esc, F11 or the button leave it; a window that was already full screen stays so, and Aria closed while in the mode starts windowed again.
- **Record finishes.** The palette button in the mode chooses how the record looks: black, tinted (see-through, in the cover's main colour), splatter or marble (in the cover's colours), or Random, which picks one for each track and keeps it for that track. The choice is kept in `settings.toml` (`vinyl_finish`). The cover sits on the record's label.
- Sharper covers in the mode: a local track's embedded picture is read at up to 1024 pixels, and a Spotify item's largest image is fetched and kept only while the mode shows it (PRIVACY says so).

### Changed

- Version 0.3.1. `settings.toml` gains `vinyl_finish`; no database change.
- While the mode shows a paused record it draws nothing new, so it costs nothing at rest.

## [0.3.0] - 2026-11-20 (Spotify)

Checked with 1250 automated tests on Windows and in CI on Linux and macOS, against a fake Spotify on the computer itself. Nothing in it has been tried against the real Spotify: no real sign-in, no real device. See `docs/testing/0.3.0-manual-check.md`.

### Added

- **Connect Spotify.** Settings, Spotify, "Connect Spotify" opens Spotify's sign-in in your browser (OAuth with PKCE: Aria never sees your password and has no client secret). The sign-in comes back to Aria on `127.0.0.1:43819`. The refresh token is kept in Windows Credential Manager, the macOS Keychain or the Secret Service, so Aria stays connected across starts; "Disconnect" deletes it. While Aria's Spotify app is in development mode, only the five accounts its owner has added can connect, and an account that is not one of them gets a notice saying so.
- **Your Spotify music in Aria.** Search (songs, albums, artists and playlists, 10 of each, as you type), Your Library (Liked Songs and your playlists), Albums (your saved albums) and Artists (the artists you follow). A click plays on one of your Spotify devices: a song from Search within its album, a liked song with the ones after it (up to 100), an album, an artist or a playlist as a whole. Local files in your Spotify library are shown and cannot be played from here. Covers come from Spotify's image servers and are kept in memory only.
- **The player bar controls Spotify.** It follows what you last started: start a Spotify item and it shows Spotify's track, cover and the device it plays on, and its play and pause, next, previous, seek, shuffle, repeat and volume (sent when you let go) act on that device; start a local track and Spotify pauses. Something started on your phone takes the bar too. The heart, mute and the sleep timer are not for Spotify and are greyed out. The devices button, a placeholder since Phase 1, lists your Spotify devices to choose the one to play on (also in Settings, Spotify, "Play on").
- A Spotify list that cannot be loaded keeps what it showed before; with nothing to show, the page says it could not be loaded. An entry Spotify describes in a way Aria cannot read is skipped, not its whole page.
- **Notices** for what can go wrong with Spotify, each once until it works again: no network, Spotify asking to wait, no active device, Premium needed for playing, an ended session, the sign-in port in use, a sign-in cancelled or taking too long.

### Changed

- Aria now makes network requests, to Spotify only and only once you connect it; PRIVACY has what is sent and kept. Before connecting, and after disconnecting, it makes none.
- Spotify is asked what is playing every 2 seconds while the bar shows Spotify, every 15 seconds otherwise, and not at all while the window is minimized.
- Version 0.3.0. `settings.toml` gains `spotify_device`; no database change.
- Linux builds need `libdbus-1-dev` and `pkg-config` (for the Secret Service).

### Not in 0.3.0

Liking and unliking tracks, adding to or editing Spotify playlists, the Spotify queue, podcasts, Spotify in the global hotkeys, offline caching of anything. Spotify's limits for development-mode apps apply: no artist top tracks (an artist plays as a whole), and search returns 10 of each kind.

## [0.2.9] - 2026-11-20 (your data: portable mode, backups, M3U playlists)

Checked with 1142 automated tests on Windows and in CI on Linux and macOS. Nothing in it has been tried by hand; see `docs/testing/0.2.9-manual-check.md`.

### Added

- **Portable mode.** With a folder named `AriaData` beside `aria.exe`, Aria keeps everything in it: its settings in `config`, the library, logs and the rest in `data`, the artwork in `cache`. Nothing goes into your user folders, so Aria can run from a USB stick. A portable copy has its own library and is its own "one copy at a time". `ARIA_CONFIG_DIR` still moves the settings.
- **Backup and restore.** Settings, Library, "Back up…" makes a folder "Aria backup <date and time>" (in UTC) in the folder you choose, with a consistent copy of the library database, made while Aria runs, and `settings.toml`. It holds your folders, the tracks' tags, favorites, playlists, history, sounds, the queue and the settings, but no music and no covers. "Restore…" checks the chosen backup (a library of this version or an older one, undamaged), and restores it when Aria starts again: the files it replaces are kept beside them, with `.before-restore` added to their names.
- **M3U playlists.** The Playlists page has "Import…", which makes a playlist of an `.m3u` or `.m3u8` file, named after it (full and relative paths and `file://` addresses are read; web addresses are skipped), and "Export…", which saves the selected playlist as an `.m3u8` with full paths and each track's length and name. Imported entries whose files are not in the library are kept, and show once their folder is added.
- **Check for updates.** Settings, About has the button. It opens the page of the newest release in your browser; Aria itself makes no request.

### Fixed

- The folder watch on macOS could go on noticing changes in a folder it had been told to let go of. It now checks every change against the folders it watches.
- Tests of the music copy read the second output before the engine had filled the copy's new input, and failed now and then on a fast machine; they now wait for it.

### Changed

- Version 0.2.9. No database or settings change.
- README's speed figures are measured again, on the release build in portable mode, with 4,000 generated files: the first frame in 83 to 107 ms on later launches, the first scan done 0.5 s after the first frame, about 104 MB when idle, and 0 to 0.3 % of one core when idle.

## [0.2.8] - 2026-11-20 (volume levelling and a sleep timer)

Checked with 1122 automated tests on Windows and in CI on Linux and macOS (on an Intel Mac). Nothing in it has been heard: no one has listened to levelled tracks or to the sleep timer's fade. See `docs/testing/0.2.8-manual-check.md`.

### Added

- **Volume levelling (ReplayGain).** Settings, Playback, "Volume levelling (ReplayGain)": Off (the default), By track or By album. Tracks then play at the level their ReplayGain tags give (in ID3v2, Vorbis comments, APE and MP4 tags), never louder than their peak allows without clipping, and lifted by 20 dB at most. "By album" keeps the level differences inside an album, and uses a track's own gain where there is no album gain. Files without these tags play as they are.
  - The tags are read from the file when the track is handed to the player; nothing is stored, so no rescan is needed and the database does not change.
  - The change takes effect from the next track.
  - A levelled track is no longer bit-perfect in exclusive mode (the indicator says "Converted"); with levelling off nothing changes.
  - The music copied to the chat is levelled too.
- **A sleep timer.** A moon in the player bar opens its menu: 15, 30, 45 minutes, 1 hour, 1 hour 30 minutes, or "After this track". While it runs the moon is lit and shows the minutes left.
  - After a time, the music fades out over its last eight seconds and pauses, and a notice says so. Play carries on at the full level.
  - "After this track" lets the track playing end, and loads the next one paused.
  - "Turn off" in the same menu stops it, also during the fade, and the music comes back to its level.
  - The timer is not kept when Aria closes. Sounds from the soundboard are not faded.

### Fixed

- With "Music also to the second device" on, the chat could miss the first second of a track on a fast machine and hear silence in its place: the music's output can open later in the engine's pass than the copy was tried, and the music queued before the copy started was not kept for it (0.2.6 kept it only once the second device began opening). It is now kept from the moment sharing is on.

### Changed

- Version 0.2.8. One new setting, `replay_gain`; no database change.
- The engine takes a gain with each track (`TrackRequest::gain`), applied before the resampler, so a gapless join keeps each side's own gain, and a new `FadeOut` command.
- **macOS and Linux files in the release.** A new workflow, `.github/workflows/release.yml`, builds Aria when a release is published, runs the tests on that build (`cargo test --release`), and attaches `Aria-<version>-macos-arm64.zip` (an `Aria.app` for Apple silicon, signed ad hoc, not by a developer) and `Aria-<version>-linux-x86_64.tar.gz` (the program, built on Ubuntu 22.04, with a desktop entry and the icon), then writes `SHA256SUMS.txt` for every file. Neither has been run by hand.
- The macOS check in CI is back on `macos-latest` (Apple silicon).
- README describes what Aria does now; what changed in each version stays in this changelog.

### Not done

- Crossfading between tracks, planned for 0.2.8 as an option, was left out: it cannot be had together with gapless joins and exclusive output in the engine as it is built. It moves to Phase 5, with the other playback features.
- Opus files' own R128 loudness tags are not read; their ReplayGain tags, if they have any, are.

## [0.2.7] - 2026-11-19 (getting music into Aria)

Checked with 1109 automated tests on Windows and in CI on Linux and macOS (on an Intel Mac). Nothing in it has been tried by hand: no double-click, no "Open with", no drop, and no watched folder in a running window. See `docs/testing/0.2.7-manual-check.md`.

### Added

- **Opening files with Aria.** `aria.exe` started with files plays them, in the order given, as the list being played. With Aria already open, the new launch hands its files to the open window, which comes forward and plays them, and quits. Files dropped on the window play the same way, and while files are held over the window it says what dropping them does.
  - A file in the library plays as its library track, with its heart and its history.
  - A file outside the library plays without being added, as asked for: its title, artist and length are read from the file. It is kept until Aria closes: it is never saved with the queue, it gets no history, and its heart in the player bar is greyed out and says why. It has no cover. Nothing in the database changes, so 0.2.6 can still open the library.
  - A folder is added to the library, as Add folder does.
  - Files Aria does not play, or cannot read, are skipped, and a notice says how many.
  - Windows starts Aria once for each of several files opened together. Files that arrive within 1.5 seconds of others go behind them in the queue, instead of replacing them.
- **"Open with".** The installer adds Aria to "Open with" for mp3, flac, wav, m4a, aac, ogg, oga, opus, aif and aiff, for this user only, without administrator rights. It does not take the default program for these files: to open them with Aria by double-click, choose Aria once with "Open with", "Always". Uninstalling removes the entries.
- **Watching the library's folders.** Music added, removed or changed in a library folder is scanned by itself, once the changes have stopped for two seconds; a scan reads only the files that changed. Only music files and folders count. A switch in Settings, Library, "Watch folders for changes", turns it off; it is on by default. Some network folders report no changes, and Rescan stays for them.

### Changed

- Version 0.2.7. One new setting, `watch_folders`; no database change.
- The single-instance pipe carries the files a second launch was started with, after the word `show`, one path per line. Aria 0.2.4 to 0.2.6 read only `show`, so a 0.2.7 launch still brings an older open copy forward (without the files).
- New dependency: `notify` 8.2 (CC0-1.0), for watching folders; `deny.toml` now allows CC0-1.0.
- `docs/PRIVACY.md`: the paths on the pipe, and the folder watch.

### Known limitations

- Several files opened together through "Open with" play in an order Windows chooses, which may not be the order shown in Explorer.
- A file played from outside the library has no cover, and cannot be added to a playlist or the favorites; add its folder to the library for that.
- A file opened within 1.5 seconds of others joins them in the queue even when it was meant to replace them.
- With watching on, a large copy into a library folder starts a scan after it ends; a copy that pauses for more than two seconds starts more than one.

## [0.2.6] - 2026-11-18 (reliability)

Checked with 1082 automated tests on Windows and in CI on Linux and macOS (on an Intel Mac). Nothing in it has been heard or tried by hand yet; see `docs/testing/0.2.6-manual-check.md`, a short check of about 20 minutes that gathers the most important open lines of every earlier list.

### Fixed

- With a saved volume of 0 (not muted) and exclusive mode on, a track whose exclusive open was refused played at full volume for a moment, until the core heard that the output was shared. The engine now takes the volume and the mute apart and decides per output: muted, nothing; exclusive, full level, as the locked slider shows; shared, the volume. A shared output plays a volume of 0 silent from its first sample.
- Opening and closing the second device ran on the engine thread. A device slow to open (Bluetooth, a sleeping USB interface; the wait is up to 7 seconds) or to close (up to 2 seconds) could stop the music when a sound fired, or 15 seconds after the last one. Both now run on threads of their own, and the music plays on. A sound for the second device waits until it is open; a sound for both devices starts on both together. The copy of the music that waits for the second device starts in step with the music, with what the music has queued, instead of a second of silence. A sound stopped while it waits never plays.
- When a microphone took longer than 7 seconds to open, Aria gave up waiting and reported it failed, but the device could still finish opening a moment later and start, briefly. The stream is now built first and started only if Aria still waits for it.
- AIFC files of uncompressed PCM that lofty does not name (`twos`, `in24`, `in32`, `23ni`, `42ni`, `raw `) were stored as compressed and shown without a badge. They now count as lossless. Files already in the library keep their old label, since a rescan reads only changed files; to relabel them, remove the folder in Settings, Library and add it again (favorites and playlists are kept by file path).
- A sound's hotkey of Ctrl+1 written into the settings or the library by hand was registered, and took the shortcut from Aria. Aria's own shortcuts are now ignored when the settings and the library are read.
- At the log level "Trace", the WASAPI output thread called the logger on every device period, though the line was dropped. Libraries that log through the `log` crate, `wasapi` among them, are now held at Debug; Aria's own lines still log at Trace.

### Changed

- The microphone's sample-rate converter works in chunks of about 2 ms instead of 1024 frames. Measured with an impulse, it adds 3 ms between 44.1 and 48 kHz and 9 ms for a 16 kHz microphone, where it added 21 ms and 63 ms. End to end through fake devices, with a 16 kHz microphone and a cable at 44.1 kHz, the microphone reached the cable 38 to 48 ms after it was spoken, where it took 100 ms (a real-time measurement on one PC; it leaves out the devices' own buffers). The music keeps the large chunks.
- Ctrl+Numpad0 to Ctrl+Numpad9 count as Aria's own shortcuts, as Ctrl+0 to Ctrl+9 do, because inside Aria the numpad's digits act as the main row's: they are refused as a sound's hotkey, and one saved before is no longer registered. Choose another, for example Ctrl+Alt+Numpad1.
- Version 0.2.6. No database or settings change.
- New direct dependency: `log` 0.4.35 (MIT or Apache-2.0), already in the build through `wasapi` and `tracing-subscriber`.
- `OutputFactory` must now be `Sync` as well as `Send`, since the second device is opened from a thread of its own.
- The macOS check in CI runs on GitHub's Intel runners: four runs in a row found no Apple Silicon runner and were cancelled unrun.
- New tests through the whole backend: a sound plays at the volume set for it, and the music volume in the chat changes what the cable gets, also while the music plays.

### Known limitations

- The music's own output still opens and closes on the engine thread; the engine holds about a second of music, so a device that is slow to open can still delay the start of playback.
- A sound for both devices waits for the second device before it starts on yours.
- What you heard before the second device opened is not in the copy: the copy starts where your music is when it opens. With a device that opens quickly this is the start of the track.

## [0.2.5] - 2026-11-18 (Aria's own icon)

Checked with automated tests on Windows and in CI on Linux and macOS. Windows reads the icon from the release `aria.exe` and from the installer. The icon was not looked at after an install, in the Start menu or the taskbar.

### Added

- Aria's own icon: a bold, rounded "A" in bright neon cyan, almost white at the top and deeper at the feet, whose crossbar is a sound wave, with a thin light rim inside its edge and a soft cyan glow around it, on a clear background. On the smallest sizes the glow and the rim are left out. It is built into `aria.exe` on Windows, so Explorer, the Start menu, the desktop shortcut, the taskbar and the list of installed programs show it; the window shows it in its title bar, the taskbar and Alt+Tab on every system; and the installer shows it too. Before, Aria had no icon of its own, and Windows showed its generic one.
- `crates/aria-app/examples/make_icon.rs`, which draws the icon from a few shapes and writes `assets/icon/aria.ico` (16 to 256 pixels) and `assets/icon/aria-256.png`. Each size is drawn on its own; on the smallest the wave becomes a plain crossbar.

### Fixed

- A microphone still opening (since 0.2.4 it opens on a thread of its own) did not count as needing the second device. If the second device had already been idle for most of its 15 seconds, for example after a sound, it could close while the microphone opened, and the microphone was then never opened, until the next change. It now keeps the second device, and if the second device fails while it opens, it is opened again with it.
- Some chat tests waited a fixed time for the engine and failed on a slow machine; they now wait for the sound itself.

### Changed

- Version 0.2.5.
- New build-time dependency on Windows: `embed-resource` 3.0.12 (MIT), which hands the icon to the Windows resource compiler. A Windows build now needs the Windows SDK's resource compiler, which the Visual Studio C++ build tools install.

## [0.2.4] - 2026-11-18 (one Aria at a time, and fixes to the chat features)

Checked with automated tests on Windows and in CI on Linux and macOS. The release build was run on one Windows PC: its log shows three later launches reaching the open copy and quitting. That the window came forward on screen, and the chat fixes, were not reported on; see `docs/testing/0.2.4-manual-check.md`.

### Added

- One Aria at a time per data folder. Starting Aria while it is already open brings the open window forward (shown, restored if minimized, and focused) instead of starting a second copy, which would write the same library database at once. If the open copy does not answer within two seconds, a message says that Aria is already open. The first copy holds a lock on `aria.lock` in the data folder; the second asks it to show itself over a local named pipe.
- The player-bar microphone icon names the microphone in its tooltip ("Microphone: <name>"), and assistive technology reads the same line. "System default" shows the default microphone's own name.

### Fixed

- The microphone hotkey turned the switch on and said "Microphone on" without a second device, though nothing could open. It now leaves it off and says to choose a second device in Settings, Soundboard, as the greyed-out switch there does.
- When the chosen music device could not be opened and the music fell back to the system default, and that default was the second device, the music copy went into the very device the music plays on, and the microphone stayed open there. Both now stop, as when the music is moved onto the second device.
- A slow or stuck microphone held the music thread for as long as it took to open (up to several seconds), so the music could run dry. The microphone now opens on a thread of its own.
- Screen readers read the microphone volume bar as a share of its 200 % range (50 % at 100 %). They now read the percentage shown beside it.

### Changed

- Version 0.2.4. No database or settings change.
- New dependency: `interprocess` 2.4.7, for the single-instance pipe. Two of its helpers are 0BSD-licensed, which `deny.toml` now allows.
- `docs/PRIVACY.md`: the lock file and the local pipe.

### Known limitations

- A copy of 0.2.3 or older does not take the lock, so 0.2.4 cannot tell that one is open, and the two can still run side by side. Close older copies before starting 0.2.4.
- Windows may refuse to bring a window forward when another program has just been used; then Aria's taskbar button flashes instead.
- Bringing the window forward is tested only as far as the request reaching the open copy; the window's own behaviour is not tested by hand yet.
- `ARIA_CONFIG_DIR` changes only the settings folder, so two copies with different settings folders still share one library and are still held to one.

## [0.2.3] - 2026-11-18 (music and microphone to the chat)

This release build was started on one Windows PC with a real library, and its log shows it starting cleanly and decoding tracks. Nobody has checked the new chat features by hand: no one has listened through a virtual cable, and no chat program was tried. See `docs/testing/music-to-chat-manual-check.md`, where every line for a person is pending. No test opens a real microphone; the microphone is tested with a fake capture only.

### Added

- "Music also to the second device" (Settings, Soundboard, off by default): the music that plays on your device is copied into the second device, for a chat that uses a virtual cable as its microphone. It has its own volume, "Music volume in the chat" (0 to 100 %, default 50 %); the player's volume and mute do not change it. Pause, seek, stop and track changes act on the copy too. The copy goes through a shared output, resampled if needed, so your own output can stay exclusive and bit-perfect.
- "Send my microphone to the second device" (off by default) and a "Microphone" choice (System default first): the microphone is captured in shared mode and mixed into the second device only, never into your own. "Microphone volume" goes from 0 to 200 %, clipped at full scale. At most 40 ms of microphone audio waits in the mix; older audio is dropped rather than letting the delay grow.
- A global hotkey that turns the microphone on and off, with a short "Microphone on" / "Microphone off" notice, checked against the sound hotkeys, "Stop all" and Aria's own shortcuts both ways.
- A microphone icon in the player bar while the microphone is open (a click turns it off), and a crossed-out one when it could not be opened.
- Finding the virtual cable: with no second device chosen, Settings, Soundboard offers an installed cable (a device whose name contains "CABLE Input", "VB-Audio", "Voicemeeter" or "Virtual Audio Cable") with a "Use it" button, or shows a three-step guide with a link to VB-CABLE's official page. With a cable chosen, it says which recording device to pick in the chat program ("CABLE Output" for VB-CABLE). Aria makes no network request; the link only opens your browser. Aria installs and changes no driver.
- Notices when the microphone cannot be opened, and when the system refuses it, with where to allow microphone access. On Windows a refusal is recognised by the access-denied code (E_ACCESSDENIED) that CPAL passes on; this was not tried on a real refusal.
- A virtual cable's recording side ("CABLE Output", or any device whose name marks it as a cable) is never opened as the microphone, chosen or as the system default, since the chat would hear itself; Settings warns, and a notice says so.
- If the second device fails while the microphone is on, the microphone shows as failed and opens again with the second device (the next sound or Play), or when it is toggled.
- English, Russian and Armenian texts for all of the above, written by the coding agent and not read by a native speaker.
- `docs/testing/music-to-chat-manual-check.md`.

### Changed

- Version 0.2.3. No database change; the settings schema version stays 1, and a 0.2.2 settings file loads with sharing and the microphone off.
- `docs/PRIVACY.md`: Aria now reads the microphone when, and only when, you turn it on with a second device chosen.

### Known limitations

- A virtual cable must be installed separately; Aria only finds it and guides. In the chat program the cable, not the real microphone, must be chosen. Playing into the real microphone without a cable is not supported. A cable whose name matches none of the known names is not found, but can be chosen by hand.
- You do not hear your own voice. There is no noise suppression or other voice processing in Aria; the chat program's own processing applies.
- The copy and your own music can drift by tens of milliseconds (the difference between the two devices' buffers); this is not corrected.
- When your output reopens, for example at a rate change in exclusive mode, the chat hears the same short silence.
- When sharing starts in the middle of a track, the chat hears up to about a second of silence first, so that the copy plays in step with your own music; your own music is not touched.
- If the second device does not keep up, the copy drops audio rather than hold up your music.
- Choosing your own music device as the second device disables the copy and the microphone.
- A microphone that fails or is refused is tried again only at the next change of the microphone, its switch, the second device or the music device (or, after a failure of the second device, when that opens again).
- When the microphone and the cable run at different rates, the resampler adds up to about 21 ms. The latency target of under 60 ms has not been measured.
- Assistive technology reads the microphone volume bar as a share of its 200 % range (50 % at 100 %); the shown label is right.
- The microphone icons (Phosphor "microphone" and "microphone-slash") have not been looked at.
- Checked by automated tests only, with fake devices, on Windows; built for Linux and macOS. On macOS microphone permission must be granted to Aria.
- The Russian and Armenian texts are not reviewed by a native speaker.
- The limitations listed for 0.2.2 and earlier still apply.

## [0.2.2] - 2026-11-16 (Phase 2c, lossless output and the soundboard)

Nobody has run this version by hand yet, and nobody has listened to it: see `docs/testing/phase2c-manual-check.md`, where every line for a person is still pending. The Windows installer and release `aria.exe` for 0.2.2 are not covered by this entry: they are built and tested separately before any release.

### Added

- Exclusive output (Windows only, off by default; Settings, Playback). The track's samples go to the device through WASAPI exclusive mode, at the track's own sample rate, with no resampling by the system mixer. It tries the track's own bit depth, then 24 bits in a 32-bit container, 32-bit integer and 16-bit, and uses the first the device accepts. If the device has no format at the track's rate, Aria opens the nearest rate it supports and resamples, and says so. If exclusive mode is refused, playback falls back to the system mixer with a notice. While it plays, other programs are silent on that device; Aria releases the device 15 seconds after pause. While the device is held exclusively the volume is locked at 100 % (mute still works); after a refused exclusive open the slider sets the level of the shared output as usual, and it locks again when an exclusive output opens. The saved volume returns when the mode is turned off. A saved volume of 0 (not muted) plays at full level while the volume is locked, as the slider shows, and is used again when the lock lifts.
- An output indicator in the player bar: the track's format and one state, "Bit-perfect", "Resampled", "Converted", "Mixed with a sound" or "System mixer", with a tooltip for each. "Bit-perfect" is shown only for an integer source of 24 bits or fewer, at gain 1.0, with no resampling, no other input and unchanged channels (mono played on both channels counts as unchanged). The 5 ms fades on start, pause, resume and seek are not bit-exact; gapless joins have no fade. ALAC is shown as "converted" because its decoder does not report a bit depth. Float sources and integer sources wider than 24 bits are never shown as bit-perfect.
- The library stores each track's bit depth. A Quality column in the track tables (Local Music and Liked) shows a "Lossless" badge (FLAC, ALAC, and WAV or AIFF whose data is integer or float PCM; A-law, µ-law and other compressed WAV or AIFF data count as lossy) or a "Hi-Res" badge (lossless and above 48 kHz or above 16 bits); a tooltip gives codec, depth and rate. A "Lossless only" toggle on the Tracks tab. ALAC is now told from AAC inside `.m4a`.
- Soundboard page: add sounds (several files at once), rename, remove, a volume per sound, a hotkey per sound, click to play, "Stop all". Up to 100 sounds; names of 1 to 50 characters; at most 6 play at once (a seventh stops the one that started first); firing a playing sound restarts it. A sound is a reference to a file: Aria never copies, changes or deletes it. Sounds are not tracks: they do not enter the queue or the history. A missing or unreadable file gives a notice when the sound is fired.
- Settings, Soundboard: a second output device and "Play sounds to" (My device, Second device, Both). The second device opens in shared mode when a sound needs it and closes 15 seconds after the last sound. With no second device, "Second device" and "Both" play on your own device.
- Global hotkeys (Settings, Soundboard, on by default): one per sound and one for "Stop all". A hotkey must include Ctrl, Alt or Win unless it is F1 to F24 or a numpad key. A hotkey used by another sound or by Aria's own shortcuts (Ctrl+0 to Ctrl+9, Ctrl+Alt+R; Space and Alt+Left/Right cannot be hotkeys at all), or held by another program, is refused with a notice and not saved. One switch turns them all off. Aria receives only the registered combinations from the system and installs no keyboard hook.
- English, Russian and Armenian texts for all of the above. The Russian and Armenian texts were written by the coding agent and have not been read by a native speaker.
- New dependencies: `wasapi` 0.27 (MIT, Windows only), `global-hotkey` 0.10 (Apache-2.0 OR MIT) and, through it, `keyboard-types` (MIT OR Apache-2.0). `cargo deny` was not run on the development PC; it runs in CI.
- `docs/testing/phase2c-manual-check.md`.

### Changed

- The library database goes from version 2 to 3: a bit-depth column and a `sounds` table are added, and every file is read once more on the first start (a big library may take a while). Favorites, playlists and history are kept. There is no way back: 0.2.1 refuses a version 3 database ("The library was saved by a newer version of Aria") and runs with the library turned off, leaving the file untouched, so 0.2.2 opens it again with nothing lost. Copy the data folder first if you may want to go back to 0.2.1.
- Version 0.2.2.

### Known limitations

- Exclusive output exists on Windows only. While it plays, other programs are silent on that device. If another program holds the device exclusively, Windows refuses Aria's shared stream too, so Aria cannot play on that device until it is released.
- Where the next track needs a different sample rate, a wider bit depth than the open output carries, or more channels, the output is closed and opened again: a short silence at that join. Tracks in the same format stay gapless.
- The first 5 ms after start, pause, resume and seek are faded and not bit-exact.
- Float sources, integer sources wider than 24 bits and ALAC are not shown as bit-perfect.
- What the device actually receives cannot be recorded through WASAPI loopback. That the samples arrive unchanged is a check by hand, best with a DAC that shows its input rate. Nobody has listened to exclusive output.
- The output thread runs at normal priority, so dropouts under heavy load are possible. Not checked.
- After a refused exclusive open Aria stays on the system mixer for that output: exclusive mode is tried again only when the output is opened again (after a pause of more than 15 seconds, at a device change, at a join that needs another format, or when you turn the mode off and on), not as soon as the device is free.
- The log level "Trace" (Settings, Log level) is for diagnostics only. When Aria starts with it, or with `ARIA_LOG=trace`, the WASAPI output thread makes a log call, which takes a lock, on every device period, even though the line is filtered out (found by reading the code; its cost was not measured). Use a lower level for listening.
- Sounds on your own device are mixed into the music stream: they break bit-perfect output while they play. They are cut when the music output is closed or reopened (a rate, depth or channel change at a join, a device change, switching exclusive mode, a device failure). A "Both" sound keeps playing on the second device if its part on your device is cut.
- A sound removed while it plays keeps playing until it ends ("Stop all" stops it).
- A sound fired while exclusive mode is on and no music plays opens your device exclusively, at the sound's own format: other programs (a video, a call) are silent on that device until 15 seconds after the last sound.
- The player's volume and mute do not apply to sounds; each sound has its own volume, and "Stop all" stops them.
- Opening and closing the second device run on the engine thread, which holds about one second of music. A device that is slow to open (Bluetooth, a sleeping USB interface; the wait is up to 7 s) or to close (up to 2 s) can briefly interrupt the music when a sound fires, or 15 seconds after the last one. A second device that fails to open is tried again, with a notice, on every sound.
- A library scan can delay the "file missing" notice for a sound by up to about 250 ms; the sound itself starts without waiting.
- Aria provides no virtual audio cable and does not read the microphone. For a voice chat, the second device must be a virtual cable that the chat program uses as its microphone; the chat hears the sounds and not your voice unless another program mixes them. No cable and no chat program were tested.
- Hotkeys were checked on Windows only, by one synthetic key press reaching a test window while unfocused and while minimized. The real Aria window has not been run with hotkeys by anyone; the final wiring is tested with a fake backend. While Aria is minimized a press may take about 100 ms to act. Games in the foreground are not tested.
- Capturing a hotkey in the dialog: the Win key cannot be captured (egui does not report it on Windows); numpad keys are set with a "Numpad" switch because egui cannot tell a numpad key from the main row; numpad `*` and `.` cannot be captured; Ctrl+C, Ctrl+X and Ctrl+V cannot be captured. Letters follow the keyboard layout.
- A global hotkey takes its combination from every other program while Aria runs, not only from Aria: for example, Ctrl+S as a sound's hotkey stops saving in editors. Turn the "Global hotkeys" switch off to give them back.
- Exclusive output and hotkeys are built for Linux and macOS where the crates support them, but verified on Windows only. Exclusive output does not exist there.
- CAF files are skipped by the library scan (as in 0.2.1), so no CAF track appears in the library; a CAF file works as a soundboard sound. IMA ADPCM WAV files (4 bits per sample) are skipped by the scan too, because lofty cannot read them; other ADPCM, A-law and µ-law WAV and AIFF files are listed as lossy. AIFC files with integer codings lofty does not name (for example in24, in32, twos) are listed as lossy too, although their data is PCM.
- Verified on this PC (Windows 11, Intel Core i3-1315U, Realtek headphones), with silence only and nobody listening: WASAPI exclusive opened the default device at 44.1 kHz and 16 bits; closing took about 42 to 49 ms; a second exclusive open was refused as busy; the device accepted 16-bit and 24-bit-in-32, mono and stereo, 32 to 192 kHz, and refused 32-bit integer and rates above 192 kHz. This is one device.
- The Russian and Armenian texts are not reviewed by a native speaker.
- The limitations listed for 0.2.1 and 0.2.0 still apply.

## [0.2.1] - 2026-11-11 (pre-release: Phase 2b, favorites, playlists, history)

Nobody has run this version by hand yet: see `docs/testing/phase2b-manual-check.md`, where every line for a person is still pending.

### Added

- Favorites: a heart column in every track table and a heart beside the title in the player bar, "Add to favorites" and "Remove from favorites" in the row menu, and a Liked page with the same table, search, sorting and row actions as Local Music.
- Playlists: a Playlists page to create, rename and delete playlists (Delete asks first); add a track from the row menu, either to a playlist in the list or to a new one ("New playlist..."); remove an entry from the row menu; reorder entries by dragging; play a playlist from any row. A line shows how many tracks of a playlist are unavailable.
- Playback history: a play counts after the track has played for 30 seconds. "Recently played" holds up to 20 tracks, each once; the newest 10,000 plays are kept.
- Home page: "Recently played" and "Recently added" (20 tracks); a click plays that list from that row.
- Settings, Playback: "Keep playback history" and "Clear playback history" (asks first).
- Favorites, playlist entries and plays are stored by file path, so they come back, in their old order, when a music folder is removed and added again. A 0.2.0 library database is upgraded in place (database version 1 to 2); the migration only adds tables. There is no way back: once 0.2.1 has opened the database, 0.2.0 refuses it ("The library was saved by a newer version of Aria") and runs with the library turned off, without folders, tracks or the saved queue. 0.2.0 leaves the file untouched, so 0.2.1 opens it again with nothing lost. To keep a library that 0.2.0 can open, copy the data folder before the first start of 0.2.1.
- English, Russian and Armenian texts for all of the above. The Russian and Armenian texts were written by the coding agent and have not been read by a native speaker.
- `docs/testing/phase2b-manual-check.md`.

### Changed

- The track table of Local Music is now shared with Liked. Playlist rows are drawn separately (a grip for dragging, no sortable headers), with the same heart and the same row-menu items, plus removing the entry.
- Version 0.2.1.

### Known limitations

- A favorite is shown as the outline heart in the accent colour, not a filled heart, because only the regular icon weight is bundled. The difference between a favorite and any other track is colour only.
- A file that is renamed or moved is a new track: it leaves favorites and playlists, and its playlist entries stay hidden until a file appears at the old path again.
- One track at a time goes into a playlist.
- A new playlist does not become the selected one automatically.
- No M3U import or export, no full history page, no play counts.
- Nobody has looked at the hearts, Liked, Playlists (including drag to reorder, which an automated pointer test covers but no person has tried), Home or the history settings in a running window. Layout with long playlist names or long titles is unchecked.
- The Russian and Armenian texts are not reviewed by a native speaker.
- The Windows installer and release `aria.exe` for 0.2.1 are not covered by this entry: they are built and tested separately before any release.
- The limitations listed for 0.2.0 still apply.

## [0.2.0] - 2026-11-10 (pre-release: Phase 2a, local player)

### Added

- Local library: add, remove and rescan music folders; a background scan reads tags and embedded artwork into a SQLite database (`library.db`) and a thumbnail cache. Aria never writes to or deletes your audio files.
- Local Music page with Tracks, Albums and Artists tabs, search, sorting and a virtualized table.
- Audio engine: Symphonia decoding (MP3, FLAC, WAV, AAC, ALAC, Ogg Vorbis, and Opus through the bundled libopus), rubato resampling, CPAL output, seeking, volume and mute, gapless transitions, output device selection and recovery when a device disappears.
- Working player bar and play queue (play next, add to queue, remove, reorder by dragging, clear); the queue is saved and restored paused at the next start.
- Playback and Library sections in Settings.
- English, Russian and Armenian texts for all of the above. The Russian and Armenian texts have not been read by a native speaker.
- Space toggles play and pause.
- Documentation: measurements on one Windows PC in the README, and a manual check list in `docs/testing/phase2a-manual-check.md`.
- Windows installer (`Aria-<version>-setup.exe`, Inno Setup script in `packaging/windows/aria.iss`): per-user, no administrator rights, Start-menu shortcut and uninstaller. Uninstalling keeps settings and the library. The portable `aria.exe` is still offered.

### Changed

- Version 0.2.0.

### Known limitations

- Files changed while Aria runs appear after a rescan or the next start.
- Gapless trimming depends on data in the file; formats without it may keep a small gap.
- Real audio output is to be verified on Windows only (by hand, pending); Linux and macOS are built and tested in CI only.
- Aria cannot edit tags.
- The audio thread runs at normal priority, so heavy system load can cause glitches.
- Hand verification by a person (listening to each format, gapless, unplugging headphones) is pending; see the manual check list.

## [0.1.0] - 2026-11-05 (pre-release: Phase 1, foundation)

### Added

- Native egui/eframe window with the final layout shell: sidebar, content area, bottom player bar and collapsible right panel.
- Nine routes with localized "Available in Phase N" empty states; navigation by mouse, `Ctrl+1...9`, `Alt+Left/Right` and mouse back/forward buttons.
- Theme system: dark, light and system themes with separate accent colours.
- Settings page and persistent `settings.toml`, with backup and defaults on corruption.
- Localization in English, Russian and Armenian, switchable live.
- File logging with daily rotation, panic logging and startup stage timings.
- Release builds on Windows open no console window; a failure to start is shown in a message box.
- GitHub Actions CI on Windows, Linux and macOS (build and tests; only Windows run by hand), and `cargo-deny` checks.
- Repository documentation and MIT / Apache-2.0 licenses.
