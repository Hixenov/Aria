# Playback

## The player bar

The bar at the bottom of the window controls what plays:

- **Shuffle**, **Previous**, **Play/Pause**, **Next** and **Repeat** (off, all, one track),
  with the seek bar under them. **Previous** goes back to the start of the track if it has
  played for more than 3 seconds, and to the track before otherwise (or to the start, if
  nothing played before it).
- On the left, the cover, the title and the artist, with a **heart** to add the track to your
  favorites. Under the artist, the track's format (for example "FLAC 24/96") and how it reaches
  your device: see [Exclusive mode and bit-perfect](#exclusive-mode-and-bit-perfect).
- On the right, from left to right: mute and **Volume**, Spotify **Devices**, **Queue**, the
  **Sleep timer**, **Lyrics**, the **Mini player** and **Full screen**.

While Spotify plays, the same controls act on Spotify (see [Spotify](spotify.md)).

## The queue

The **Queue** button shows the queue in the right panel:

- **Now playing**, then **Next in queue** (tracks you added with **Play next** or **Add to
  queue**), then **Next from list** (the rest of the album, playlist or list you started
  from).
- Drag the tracks you added to reorder them, or remove one with its button. **Clear queue**
  removes all the tracks you added; the rest of the list stays. These buttons show once you
  have added tracks.
- **Shuffle** in the queue puts the tracks you added in a random order, once (it shows when you
  have added two or more). The **Shuffle**
  button in the player bar is different: while it is on, the list you play from plays in a
  random order.
- **Double-click** a track in the queue to play it at once.

The queue is kept when you quit, and comes back paused the next time.

## The sleep timer

The moon button in the player bar stops the music after **15 minutes**, **30 minutes**, **45
minutes**, **1 hour**, **1 hour 30 minutes**, or **After this track**. A timer in minutes fades
the music out and pauses it, and until then Aria shows the minutes left; **After this track**
pauses when the track ends. **Turn off** cancels it. The sleep timer is for your
own music, not Spotify.

## Sound settings

Settings, Playback:

- **Output device:** where Aria plays. "System default" follows the device your system uses.
  If a device disappears (headphones unplugged), Aria switches to another one and says so.
- **Gapless playback:** albums meant to play without pauses between tracks (live albums,
  DJ mixes) play that way. A file without gapless information may keep a small gap.
- **Crossfade:** fades each track into the next over up to 12 seconds. Off by default.
- **Volume levelling (ReplayGain):** plays tracks at an even level, **By track** or **By
  album**, as the ReplayGain tags in the files say. Files without these tags play as they
  are. It takes effect from the next track.
- **Exclusive mode** (Windows only), below.
- **Keep playback history** and **Clear playback history**: see
  [Favorites, playlists and history](favorites-and-playlists.md#history).

## The equalizer

Settings, Equalizer, **Use the equalizer**: ten bands from 31 Hz to 16 kHz and a **Preamp**,
each from -12 to +12 dB, with presets (Flat, Bass boost, Treble boost, Vocal, Rock, Pop, Jazz,
Classical, Electronic). Moving a band makes the preset "Custom"; **Reset** sets everything back
to flat. Changes glide in without a click. With the equalizer off the music plays untouched.

The equalizer works on Aria's own playback, not on Spotify, which plays in its own player.

## Exclusive mode and bit-perfect

On Windows, Settings, Playback, **Exclusive mode** sends the music to your device directly, at
the track's own sample rate, instead of through the Windows mixer. While Aria plays, other
programs are silent on that device; Aria lets it go 15 seconds after you pause. The volume
slider is locked at 100 % while Aria holds the device: set the level on the device or the
amplifier.

The player bar shows how the music reaches the device:

| Shown | Meaning |
|-------|---------|
| Bit-perfect | The track's samples reach the device unchanged. |
| Resampled | Exclusive output at a rate the track does not have. |
| Converted | Exclusive output, but the samples are changed: a lossy or float source, more than 24 bits, volume levelling or the equalizer, changed channels, or muted. |
| Mixed with a sound | A soundboard sound is playing into the stream. |
| System mixer | Playing through the Windows mixer, which may change the samples. |

The [README](../../README.md#exclusive-mode-and-what-bit-perfect-means-here) explains exactly
when Aria says "Bit-perfect", and what that does not promise.
