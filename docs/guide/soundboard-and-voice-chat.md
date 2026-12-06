# Soundboard and voice chat

## The soundboard

The **Soundboard** page plays short sounds with a click or a hotkey: up to 100 of them.

1. **Add sounds…** and choose audio files (any format Aria plays). A sound is a link to its
   file: Aria never copies, changes or deletes it.
2. Click a sound to play it from the start; clicking a playing sound starts it again. Up to 6
   play at once. **Stop all** stops them.
3. Right-click a sound to **Rename** it (1 to 50 characters), set its **Hotkey…**, its
   **Volume**, or **Remove** it.

Sounds are not music: they do not go into the queue or the history, and the player's volume
and mute do not apply to them; each has its own volume.

### Hotkeys

A sound's hotkey plays it even while another program has the focus. Settings, Soundboard has a
**Hotkey for Stop all**, and the **Global hotkeys** switch turns them all off.

- In the hotkey dialog, press the keys together. Escape cancels; Delete or Backspace clears the
  hotkey.
- A hotkey needs Ctrl, Alt or Win (Command on a Mac), unless its key is an F key or a numpad
  key.
- Aria's own shortcuts (Ctrl+0 to Ctrl+9, Ctrl+Alt+R) and a hotkey another program holds can't
  be used.
- While Aria runs, a hotkey belongs to Aria in every program: Ctrl+S as a hotkey stops saving in
  editors. Turn **Global hotkeys** off to give the keys back.

Aria receives only the combinations you set; it reads no other keystrokes.

### Where sounds play

Settings, Soundboard, **Play sounds to**: **My device** (where the music plays), **Second
device**, or **Both**, with the **Second device** chosen below. Sounds on your own device are
mixed into the music, so it is not bit-perfect while they play.

## Music and your microphone in a voice chat

A chat program (Discord, a game, a call) only listens to a recording device. To let your
friends hear your music, sounds and voice through Aria, you need a **virtual audio cable**, a
free program that gives you a pretend speaker and microphone joined together. Aria does not
install one itself.

1. Install a virtual cable, for example VB-CABLE from its
   [official page](https://vb-audio.com/Cable/). Settings, Soundboard links to it when no cable
   is found.
2. Restart Aria, or open Settings again. Aria finds the cable and offers it: click **Use it**.
   (A cable Aria does not know can be chosen by hand as the **Second device**.)
3. In Settings, Soundboard:
   - turn on **Music also to the second device** for your music; **Music volume in the chat**
     sets how loud it is for the others (your own volume and mute do not change it);
   - to be heard, turn on **Send my microphone to the second device** and choose your
     **Microphone**; **Microphone volume** goes from 0 to 200 %;
   - **Play sounds to** "Second device" or "Both" for the soundboard.
4. In the chat program, choose the cable's recording side as your microphone: for VB-CABLE,
   **CABLE Output**. Settings tells you which.

While your microphone is sent, the player bar shows a microphone icon; click it to turn the
microphone off. A hotkey can turn it on and off (Settings, Soundboard, **Hotkey to turn the
microphone on or off**). Aria does not record or keep your voice: it goes only to the cable.
You do not hear yourself, and there is no noise suppression.

If the music level in the chat seems not to change, turn off the chat program's automatic
microphone levelling (in Discord, "Automatic gain control").

The [README](../../README.md#music-and-your-microphone-in-a-voice-chat) has the fine print:
delays, exclusive mode with a cable, and what happens when the cable fails.
