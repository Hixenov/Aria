# Aria 0.4.4: track-change notifications

Status: my calls. On 2026-11-29 the user answered the opening question with "начинай работы и
делай всё с фазой5 сам релиз" ("start the work, do everything with Phase 5 yourself, release"),
so every choice below is mine.

## Intent

The last piece of Phase 4. When a new track starts while Aria isn't in front, the system shows
a small, silent notification with the title, the artist and the album, so you can see what came
on without switching to Aria.

## Goals

- **The switch.** Settings, General: "Notify when the track changes" (`notify_track_change`),
  **on** by default. It only ever shows while Aria is in the background, it is silent, and each
  system lets you turn Aria's notifications off too.
- **When.** The track that plays (the same one the system media controls get: the local track,
  or Spotify's while the player bar shows Spotify) changes to another, and it is playing.
  - Only while Aria is in the background: its window hidden (tray), minimized, or not focused,
    and the mini-player not open (it shows the track already).
  - Not for the track already there when Aria starts, not for pause and resume, not for a seek,
    not when the same track plays again (repeat one).
  - It waits until the new track has played for 1.5 seconds, so skipping through five tracks
    shows only the one you stop at.
- **What.** The title as the heading; the artist, and " — album" when there is one, below. The
  cover when it is a local file (Aria's artwork cache); otherwise none, or Aria's icon where the
  system shows one.
- **One at a time.** A new one replaces the last one, where the system can: Windows (the same tag)
  and Linux (the same id). macOS keeps each.
- **Silent.** No sound on any system: Windows `<audio silent="true"/>`, Linux `suppress-sound`
  and low urgency, macOS no sound name.
- **Click (Windows).** A click on the notification while Aria runs brings the window back.
  Elsewhere a click does what the system does by default.

## Per system

- **Windows.** WinRT toasts through the `windows` crate (0.62.2, already in the tree through
  souvlaki and cpal) with the features `UI_Notifications`, `Data_Xml_Dom` and `Foundation`.
  Toasts from a program without a package need an app id the system knows: Aria writes
  `HKCU\Software\Classes\AppUserModelId\io.github.hixenov.aria` with `DisplayName` = `Aria` and
  `IconUri` = a PNG of its icon in its cache folder, when the switch is on, before the first
  toast. The uninstaller deletes that key.
- **Linux and the BSDs.** `notify-rust` 4.18.2 (zbus 5, the same zbus ksni brings), the
  freedesktop notification service; `transient` so it isn't kept in a history.
- **macOS.** `mac-notification-sys` 0.6.15 with the bundle id `io.github.hixenov.aria`, so it
  is never sent in another app's name.
- On Linux and macOS showing happens on a worker thread, never on the UI thread. On Windows a
  toast is made and shown on the UI thread (a few milliseconds; WinRT is ready there because
  winit initializes OLE for drag and drop).
- Corrected after the final review: the first track seen counts as the starting one (the
  queue comes back a few frames after start); a pending track's count starts over while
  nothing plays; Spotify is polled while minimized for the notifications too; on Linux the last
  handle is kept; macOS only names itself from inside `Aria.app`.

## Non-goals

- No notification for anything else (downloads, errors). No buttons on the notification.
- No cover for Spotify tracks: Windows can't show web images for a program without a package,
  and Aria would have to download it just for this.

## Constraints

- No `unwrap`/`expect` outside tests, no `unsafe`, no `#[allow]`.
- Tests never show a real notification and never touch the real `AppUserModelId` key: the
  registry code is tested under a throwaway `HKCU\Software\AriaTest-<unique>` key, the app's
  logic with a fake.
- Nothing is sent anywhere.

## Approaches considered

1. **Own WinRT code on Windows, notify-rust on Linux, mac-notification-sys on macOS (chosen).**
   Windows needs the tag, the silent audio and the app id, which Aria then controls itself.
2. notify-rust everywhere. Its Windows backend has no replace-by-tag, and its 4.19 needs zbus 6,
   a third copy of zbus next to ksni's 5.
3. No system notification, an in-app toast. Useless while Aria is hidden, which is the point.

## Left to the builder

The module layout; the exact wording of the strings.
