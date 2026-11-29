# Aria 0.5.0: lyrics

Status: my calls (the user handed Phase 5 to me on 2026-11-29: "делай всё с фазой5 сам релиз").

## Intent

Phase 5 opens with lyrics, the button the player bar has shown disabled ("Phase 5") since
Phase 1. The lyrics of what plays, in time with it when they are synced, from the files you
already have first, and from LRCLIB, a free public lyrics database, only if you allow it.

## Goals

- **Where.** The lyrics button opens the right panel on a new "Lyrics" view; the panel's title
  row switches between "Queue" and "Lyrics". The button shows as on while the lyrics show.
- **Sources, in order:**
  1. A sidecar `.lrc` file next to the audio file (`Song.lrc` for `Song.flac`).
  2. Lyrics embedded in the file's tags (lofty's `Lyrics`, then `UnsyncLyrics`: ID3 `USLT`,
     Vorbis `LYRICS`/`UNSYNCEDLYRICS`, MP4 `©lyr`); an embedded text in LRC form counts as
     synced. ID3 `SYLT` is not read (lofty has no generic key for it).
  3. LRCLIB (`https://lrclib.net/api/get`), only while "Look up lyrics online" is on.
- **Online is opt-in.** `lyrics_online`, off by default. While off, the lyrics view of a track
  with no local lyrics says so and offers one button, "Look up on LRCLIB", with a line saying
  what is sent: the title, the artist, the album and the length, to lrclib.net. The button turns
  the setting on. Settings, General has the same switch.
- **Synced lyrics** (LRC time tags): the current line is highlighted and kept in view; a click on
  a line seeks there (local tracks and Spotify alike). Lines before the first tag show at the
  start. **Plain lyrics** scroll as text.
- **Spotify tracks** get lyrics from LRCLIB only (Aria has no file for them).
- **Cache.** LRCLIB answers are kept in Aria's cache folder (`lyrics/<sha256>.json` of artist,
  title, album and length), found and not found alike; "not found" is asked again after 7 days.
  Local lyrics are read again each time (they are cheap and may change).
- **States the view shows:** looking, the lyrics, "No lyrics found", "Instrumental" (LRCLIB says
  so), the online offer, and "Couldn't reach LRCLIB" with a Retry button.

## Non-goals

- No editing or saving lyrics, no translation, no karaoke word timing (word tags inside a line
  are dropped), no lyrics in the mini-player or the full-screen record yet.
- Nothing from Spotify's own lyrics (that would be a private endpoint).

## Constraints

- A new crate `aria-lyrics`: the LRC parser and the LRCLIB client (ureq 3.5.2 like
  `aria-update`, HTTPS only, a 10 s timeout, the `User-Agent` `Aria/<version>
  (https://github.com/Hixenov/Aria)` as LRCLIB asks). No other new dependency.
- The lookup runs on a thread of its own (`aria-core`'s `lyrics_service`, started by the app
  the first time the lyrics show); the UI never waits.
- Tests never reach the network: the client is tested against a local fake server.
- PRIVACY.md says what is sent, to whom, and when.

## Approaches considered

1. **Local first, then LRCLIB behind a switch (chosen).** Works offline, sends nothing unless
   asked.
2. LRCLIB always. Simplest, but sends what you play to a third party without asking.
3. Local only. Most tracks have no local lyrics, so the feature would mostly be empty.

## Left to the builder

The module layout, the wording of the strings, the scroll animation.
