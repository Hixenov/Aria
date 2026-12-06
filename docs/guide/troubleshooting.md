# When something doesn't work

Aria tells you about problems in short notices at the bottom of the window. Here is what the
common ones mean. Spotify's own notices are on the [Spotify](spotify.md#if-spotify-does-not-work)
page.

## Music and the library

| Aria says | What to do |
|-----------|------------|
| No music yet / Your library is empty | Add a folder with your music: Local Music, **Add folder**. |
| … files or folders couldn't be read and were skipped. | Some files are damaged, in a format Aria doesn't play, or not readable by your user. The rest of the library is fine. |
| The folder … can't be reached, or all its files were moved or deleted. | Plug the drive in or reconnect the network folder, or remove the folder in Settings, Library. Its tracks are kept until then. |
| This folder is already in your library. / This folder is inside a folder that's already in your library. | Nothing to do: its music is already there. |
| Music I copied into a folder doesn't show up. | Turn on **Watch folders for changes** (Settings, Library), or click **Rescan** on Local Music. Some network folders never report changes. |
| A track lost its heart or left a playlist. | It was renamed or moved: to Aria that is a new track. |
| The library database was damaged, so a new one was started. | Aria kept the old file as a backup and starts again; restore a [backup](updates-and-your-data.md#backups) if you have one. |
| The library was saved by a newer version of Aria, so it's turned off. | Install the newer Aria again. |

## Playback

| Aria says | What to do |
|-----------|------------|
| Couldn't play …, so it was skipped. | The file is damaged or in a coding Aria doesn't play. The next track plays. |
| The audio device isn't available, so Aria switched to another one. | Nothing to do: Aria keeps your choice and goes back to that device the next time it opens the output, for example after a pause of 15 seconds. |
| No audio device is available, so playback is paused. | Connect headphones or speakers, then press play. |
| Exclusive mode isn't available on this device right now… | Another program may hold the device exclusively, or the device refuses it. Aria plays through the system mixer meanwhile. |
| No sound from other programs while Aria plays. | That is exclusive mode (Settings, Playback). Pause Aria for 15 seconds, or turn the mode off. |
| The volume slider doesn't move. | Exclusive mode is on: set the level on the device. |

## Updates

| Aria says | What to do |
|-----------|------------|
| Aria … is still being published | The release is not finished yet. Aria asks again an hour later. |
| Couldn't check: no connection to GitHub | Check your connection; Aria tries again later. |
| Couldn't check: the update isn't signed by Aria's key | The release's files don't match their signature. Nothing was downloaded. Please [report it](https://github.com/Hixenov/Aria/issues). |
| The downloaded update was damaged and has been deleted. | Aria downloads it again at the next check. |

## Settings and starting

| Aria says | What to do |
|-----------|------------|
| Your settings file couldn't be read, so defaults were restored. | Aria kept a copy of the old file in the settings folder (Settings, Advanced, **Open settings folder**). |
| Couldn't save settings. | The settings folder can't be written; Aria tries again after your next change. |
| Aria is already open (when starting it) | Another Aria didn't answer. Switch to it, or close it (in Task Manager if it hangs), and start Aria again. |
| Windows SmartScreen or macOS refuses to open Aria. | Aria has no code signature from Microsoft or Apple; see [Getting started](getting-started.md#install-aria). |

## Reporting a problem

If something still doesn't work, please [open an issue](https://github.com/Hixenov/Aria/issues)
with your Aria version (Settings, About), your system, and what you did. The log files (Settings,
Advanced, **Open log folder**) help; they hold no music, but read them before you share them, as
they can name your folders when the log level is Debug or Trace.
