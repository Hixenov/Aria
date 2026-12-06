# Spotify

Aria shows your Spotify library beside your own music and plays it, but the sound always
comes from Spotify's own player: a Spotify app on one of your devices, or a small Edge or
Chrome window that Aria opens for Spotify's web player. Aria itself never decodes, records or
downloads Spotify music.

You need:

- a **Spotify Premium** account to play (browsing works without it);
- while Aria's Spotify app is in Spotify's development mode, your account must be on its
  allow-list: only the accounts its owner has added (up to 5) can connect. Otherwise Aria
  says "This Spotify account isn't on Aria's allow-list yet".

## Connecting

1. Settings, Spotify, **Connect Spotify**. Aria opens Spotify's sign-in page in your browser
   and shows "Waiting for the browser…".
2. Sign in to Spotify there and agree. The page then says you are connected and can be closed.
3. Settings shows "Connected as" your name, and the Spotify pages fill with your music.

Aria never sees your Spotify password: you type it on Spotify's own page. Aria keeps the
sign-in in your system's keyring (Windows Credential Manager, the macOS Keychain, the Secret
Service on Linux), so you stay connected. On a Linux system without a keyring, you connect again
each time Aria starts.

**Disconnect** in Settings, Spotify makes Aria forget the sign-in and your Spotify library.

## Your Spotify music

- **Search:** Songs, Albums, Artists and Playlists on Spotify that match what you type.
- **Your Library:** your Liked Songs and your playlists. Click one of your own playlists to see
  its tracks; Spotify does not show what is in playlists you only follow, but a click plays
  them.
- **Albums:** the albums you saved on Spotify. **Artists:** the artists you follow; a click
  plays the artist, with the tracks Spotify picks.
- **Refresh library** in Settings, Spotify reads your library again.

Click a track, an album or a playlist to play it. Spotify's limits for apps in development mode
apply: search shows up to 10 results of each kind, and there are no artist "top tracks".

## Where Spotify plays

The **Devices** button in the player bar lists your Spotify devices (a phone, a speaker, the
Spotify app on a computer). Choose one, or **The active device** to play wherever Spotify is
already playing. Settings, Spotify, **Play on** sets the same choice.

### Playing in Aria

With **Play in Aria** on (Settings, Spotify), Spotify can play on this computer without the
Spotify app: Aria opens a small Edge or Chrome window with Spotify's web player and closes it
when you quit. "Aria (this computer)" then shows among the devices.

- You can minimize that window, but closing it stops Spotify in Aria; press play to open it
  again.
- Without Edge or Chrome, Spotify plays in a tab of your default browser; click **Start**
  there.
- The first time, Aria may ask you to **Reconnect** once (Settings, Spotify), so that Spotify
  lets Aria play music itself.

## Controlling Spotify

While Spotify plays, the player bar controls it: play and pause, next, previous, seek, volume,
shuffle and repeat. Starting one of your own tracks pauses Spotify, and starting Spotify pauses
your own music.

The equalizer, the visualizer, the sleep timer, crossfading and volume levelling work only on
Aria's own playback, not on Spotify.

## Likes and playlists

- The **heart** beside a Spotify track adds it to your Spotify Liked Songs, or takes it out.
- Right-click a Spotify track to add it to one of your playlists, or to a new playlist.
- In one of your own playlists, right-click a track, **Remove from this playlist**. Spotify
  removes every copy of that track from the playlist.

If Aria says to reconnect to like tracks and edit playlists, click **Reconnect** in Settings,
Spotify once: Spotify asks you to allow these too.

## If Spotify does not work

| Aria says | What to do |
|-----------|------------|
| Playing on Spotify devices needs Spotify Premium. | Playing needs Premium; browsing does not. |
| No Spotify device is active. Open Spotify on a device first. | Open the Spotify app on a phone or computer, or turn on Play in Aria. |
| Aria can't receive the sign-in: port 43819 on this computer is in use. | Another program uses that port. Close it and connect again. |
| Spotify asked Aria to wait … before asking again. | Spotify limits how often an app may ask. Aria sends nothing until then, and connecting works again after that. |
| This browser can't play Spotify. | Install Chrome or Edge. |
| Your Spotify session has ended. | Connect again in Settings, Spotify. |

What Aria sends to Spotify, and what it keeps, is in [PRIVACY.md](../PRIVACY.md).
