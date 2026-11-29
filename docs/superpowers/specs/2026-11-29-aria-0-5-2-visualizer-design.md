# Aria 0.5.2: visualizer

Status: my calls (Phase 5 handed to me on 2026-11-29: "делай всё с фазой5 сам релиз").

## Intent

The full-screen record already turns with the music; the bars make it look like it listens.

## Goals

- 48 bars along the bottom fifth of the full-screen record, 40 Hz to 16 kHz spaced by pitch,
  each the loudest frequency of its band through a Hann window, from −60 dB to full scale.
- They rise at once and fall at 1.6 heights a second; with nothing new playing they fall to 0.
- After the equalizer and before the volume, so a quiet volume still shows the music.
- On by default ("Visualizer in full screen" in Settings, General); local playback only.

## How

- `aria-audio::scope`: `Scope`, a 2048-sample mono ring of atomics written per frame by the
  music's mixer input (`Taps.scope`), read by the UI with `latest`; `spectrum` is a radix-2
  FFT, no new dependency.
- The engine owns one `Scope`; `EngineHandle::scope` and `BackendHandle::scope` hand it to the
  app (`AppDeps.scope`), whose `Visualizer` smooths the bars and passes them to the vinyl view.

## Approaches considered

1. **A sample tap in the mixer and an FFT on the UI thread (chosen).** Shows what is heard,
   with no work on the audio thread beyond a store per frame.
2. Analysis on the decode side: ahead of what is heard by the ring's second or two.
3. An FFT crate: not needed for one 2048-point transform a frame.
