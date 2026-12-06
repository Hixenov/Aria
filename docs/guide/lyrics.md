# Lyrics

The **Lyrics** button in the player bar shows the lyrics of the playing track in the right
panel. The [full-screen record](full-screen-and-mini-player.md) shows them beside the record
too, with the current line in the middle.

- **Synced lyrics** (with a time for each line) light up the current line as the music plays.
  Click a line to play from there.
- **Plain lyrics** (without times) show as text you can scroll.

## Where lyrics come from

Aria looks, in this order, for:

1. a `.lrc` file beside the track with the same name (`Song.flac` and `Song.lrc`), in UTF-8,
   UTF-16, Windows-1251 or Windows-1252;
2. lyrics in the track's own tags;
3. LRCLIB (lrclib.net), a free lyrics database, but only once you allow it.

When a track has no lyrics of its own, the panel offers **Look up on LRCLIB**. Clicking it turns
on **Look up lyrics online** (Settings, Lyrics), for every track from then on. Aria then sends
LRCLIB the track's title, artist, album and length, nothing else. Turn the switch off to stop.

A Spotify track has no `.lrc` file or tags, so its lyrics can only come from LRCLIB, once you
allow it.

## Limits

- Lyrics show in the right panel and the full-screen record, not in the mini-player.
- Chinese, Japanese and Korean lyrics show as boxes: none of Aria's fonts has those characters.
