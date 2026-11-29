# Aria 0.5.1: equalizer

Status: my calls (Phase 5 handed to me on 2026-11-29: "делай всё с фазой5 сам релиз").

## Intent

An equalizer for Aria's own playback: shape the sound with ten sliders or a preset, heard at
once, and never touching the music when it's off.

## Goals

- Settings gets an Equalizer card: a switch (off by default), a preset menu, a preamp and ten
  bands (31 Hz to 16 kHz, octaves), each −12 to +12 dB in 0.5 dB steps, and Reset.
- Presets: Flat, Bass boost, Treble boost, Vocal, Rock, Pop, Jazz, Classical, Electronic. Each
  lowers the preamp by about its largest boost. Settings that match no preset show "Custom".
- A change is heard within one audio buffer, without a click: the filters run on the output's
  real-time thread and keep their state across changes.
- Off, or all at 0 dB, the music passes bit for bit, and exclusive mode's "bit-perfect" path
  says so; on, it doesn't.
- Only the music's input: not the soundboard, the microphone, or the copy for a call.

## How

- `aria-audio::eq`: RBJ peaking biquads (Q 1.41) in f64, transposed direct form II, per
  channel; `EqShared` (atomics plus a version) and `EqRun` (one output's filters, made off the
  real-time thread).
- The mixer runs an input's `EqRun` per frame; `AudioOutput::add_music_input` makes the
  music's input with it. The engine owns one `EqShared` and takes `SetEqualizer`.
- `aria-core` keeps `EqualizerSettings` (sanitized, lenient) and the playback service sends
  `SetEqualizer` when it changes.

## Non-goals

- Spotify (it plays in its own player), more bands, a graphical curve, per-track settings.

## Approaches considered

1. **Filters in the mixer, on the real-time thread (chosen).** Changes are heard at once.
2. Filters on the decode side, before the ring: simpler, but a change takes the ring's second
   or two to be heard.
3. A DSP crate. Not needed for ten biquads, and it would be a new dependency.
