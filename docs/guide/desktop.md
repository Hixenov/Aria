# Aria on your desktop

Everything here is in Settings, General.

## The tray

Aria's icon sits in the system tray (the notification area on Windows, the menu bar on macOS).

- **Left click on Windows:** shows or hides Aria. On macOS, and on Linux desktops that do not
  pass the click on to Aria, a click opens the menu below.
- **Right click on Windows:** a small window with the cover, the controls, the seek bar and the
  volume, and **Open Aria**, **Mini player** and **Quit Aria**. Esc closes it.
- **On macOS and Linux:** a menu with **Show Aria** or **Hide Aria**, **Play** or **Pause**,
  **Next**, **Previous** and **Quit Aria**.

Two switches, both off by default, keep Aria playing out of your way:

- **Minimize to tray:** minimizing the window hides Aria in the tray instead of the taskbar.
- **Close to tray:** the window's close button hides Aria in the tray, and the music keeps
  playing. Quit from the tray icon's menu.

On Linux these need a desktop that shows tray icons, and Close to tray does not work on
Wayland, where the close button still quits. Starting Aria again always brings the window
back.

## One Aria at a time

Only one Aria runs at a time. Starting it again, or opening a file with it, brings the open
window forward (and plays the file there).

## Start with the system

**Start with the system** starts Aria when you log in. It waits in the tray and plays nothing
until you ask. Where it can't wait in the tray, it starts minimized.

## Track notifications

**Notify when the track changes** shows a silent system notification with each new track while
Aria is in the background: hidden, minimized or behind another window. It is on by default;
turn it off here.

## Media keys

**Show in the system's media controls** (on by default) lets the play/pause, next and previous
keys of your keyboard or headset control Aria, also while it is in the background. The system
also shows what plays:

- Windows: in the volume pop-up and on the lock screen, with the cover and a seek bar;
- macOS: in Now Playing, in Control Centre;
- Linux: to any MPRIS player control (most desktops' sound menus have one).

Turn it off if another program should get the media keys.
