# Your music library

Aria's library is a list of the music in folders you choose. It reads the files' tags (title,
artist, album, track number) and their embedded covers, and keeps what it read in a small
database on your computer. Your audio files are never changed, moved or deleted.

Aria plays MP3, FLAC, WAV, AIFF, AAC and ALAC (in `.m4a`), Ogg Vorbis and Opus. CAF files and
ADPCM WAV files are skipped.

## Adding and removing folders

- **Add a folder:** Local Music, **Add folder**, or Settings, Library. Dropping a folder on
  Aria's window adds it too. A folder inside one that is already in the library, or the same
  folder twice, is refused, since its music is already there.
- **Remove a folder:** Settings, Library, **Remove** beside it. The folder leaves the library;
  its files stay on disk.
- **A folder that can't be reached** (an unplugged drive, a network folder that is offline) is
  marked "Can't be reached" in Settings. Its tracks are kept until you remove the folder.

## Keeping the library up to date

With **Watch folders for changes** on (Settings, Library), music you copy into, delete from or
change in your folders shows up by itself, a couple of seconds after the copying stops. Some
network folders do not report changes: use **Rescan** on the Local Music page for them.

A file that is renamed or moved counts as a new track: it leaves your favorites and
playlists. Aria cannot edit tags; change them in another program, and Aria reads them again.

## Local Music

Local Music has three tabs:

- **Tracks:** every track. Click a column header (Title, Artist, Album, Duration) to sort by
  it, and click it again to reverse the order. The search box finds tracks by title, artist or
  album.
- **Albums** and **Artists:** click one to see its tracks; **All tracks** goes back.

The **Quality** column shows **Lossless** for FLAC, ALAC, WAV and AIFF, and **Hi-Res** for
lossless files above 48 kHz or 16 bits. **Lossless only** hides everything else.

- **Double-click** a track to play it; the tracks after it in the list follow.
- **Right-click** a track for **Play**, **Play next**, **Add to queue**, **Add to favorites**
  and **Add to playlist**.
- The **heart** beside a track adds it to your favorites (see
  [Favorites, playlists and history](favorites-and-playlists.md)).

## Playing files from outside the library

You can play audio files without adding them to the library:

- double-click a file whose "Open with" program is Aria (the Windows installer adds Aria to
  "Open with" for audio files), or choose Aria under "Open with";
- drop files on Aria's window;
- start `aria.exe` (or `aria`) with the files as arguments.

Such a file plays for this session only and has no heart; its tooltip says to add its folder
in Settings, Library to keep it. If Aria is already open, the open window plays the files. A
dropped or opened folder is added to the library instead.

## Covers

Aria keeps the covers it found in a cache. Settings, Library, **Clear artwork cache** deletes
them; the next scan reads them again.
