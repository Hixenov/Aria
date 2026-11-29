//! The equalizer (since 0.5.1): ten peaking bands and a preamp, applied to the music only.
//!
//! [`EqShared`] holds the settings where any thread can change them; [`EqRun`] is the filters
//! of one output, run on its real-time thread, which picks up a change at its next buffer and
//! keeps its filters' state, so a slider moves the sound without a click. Off, or with every
//! band and the preamp at 0 dB, the music passes untouched.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};

/// The bands' centres, in hertz.
pub const BANDS_HZ: [f32; BANDS] = [
    31.0, 62.0, 125.0, 250.0, 500.0, 1_000.0, 2_000.0, 4_000.0, 8_000.0, 16_000.0,
];
/// How many bands there are.
pub const BANDS: usize = 10;
/// How far a band or the preamp may go either way, in decibels.
pub const MAX_DB: f32 = 12.0;
/// Each band's width: about an octave.
const Q: f64 = 1.41;

/// The equalizer's settings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EqParams {
    pub on: bool,
    /// Each band's gain, in decibels.
    pub bands_db: [f32; BANDS],
    /// The level before the bands, in decibels, to keep boosts from clipping.
    pub preamp_db: f32,
}

impl Default for EqParams {
    fn default() -> Self {
        Self {
            on: false,
            bands_db: [0.0; BANDS],
            preamp_db: 0.0,
        }
    }
}

impl EqParams {
    /// These settings with every value a finite number within [`MAX_DB`].
    pub fn clamped(mut self) -> Self {
        let clamp = |db: f32| {
            if db.is_finite() {
                db.clamp(-MAX_DB, MAX_DB)
            } else {
                0.0
            }
        };
        for band in &mut self.bands_db {
            *band = clamp(*band);
        }
        self.preamp_db = clamp(self.preamp_db);
        self
    }

    /// Whether the music would pass untouched.
    pub fn is_flat(&self) -> bool {
        !self.on || (self.preamp_db == 0.0 && self.bands_db.iter().all(|db| *db == 0.0))
    }
}

/// The settings, shared between the engine and the outputs' real-time threads.
#[derive(Debug, Default)]
pub struct EqShared {
    on: AtomicBool,
    bands: [AtomicU32; BANDS],
    preamp: AtomicU32,
    /// Bumped after every change, last, so a reader that sees it sees the values.
    version: AtomicU64,
}

impl EqShared {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    /// Takes new settings.
    pub fn set(&self, params: EqParams) {
        let params = params.clamped();
        self.on.store(params.on, Ordering::Relaxed);
        for (band, db) in self.bands.iter().zip(params.bands_db) {
            band.store(db.to_bits(), Ordering::Relaxed);
        }
        self.preamp
            .store(params.preamp_db.to_bits(), Ordering::Relaxed);
        self.version.fetch_add(1, Ordering::Release);
    }

    /// The settings now.
    pub fn get(&self) -> EqParams {
        let mut bands_db = [0.0; BANDS];
        for (db, band) in bands_db.iter_mut().zip(&self.bands) {
            *db = f32::from_bits(band.load(Ordering::Relaxed));
        }
        EqParams {
            on: self.on.load(Ordering::Relaxed),
            bands_db,
            preamp_db: f32::from_bits(self.preamp.load(Ordering::Relaxed)),
        }
    }

    fn version(&self) -> u64 {
        self.version.load(Ordering::Acquire)
    }
}

/// One biquad's coefficients, normalized so `a0` is 1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Coefficients {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
}

impl Coefficients {
    /// A peaking filter at `hz` of `db` (RBJ's cookbook), for `rate` samples a second. A band
    /// at or above half the rate, or at 0 dB, passes through.
    fn peaking(hz: f32, db: f32, rate: u32) -> Self {
        let nyquist = f64::from(rate) / 2.0;
        if db == 0.0 || f64::from(hz) >= nyquist * 0.95 || rate == 0 {
            return Self::pass();
        }
        let a = 10f64.powf(f64::from(db) / 40.0);
        let w0 = std::f64::consts::TAU * f64::from(hz) / f64::from(rate);
        let alpha = w0.sin() / (2.0 * Q);
        let cos = w0.cos();
        let a0 = 1.0 + alpha / a;
        Self {
            b0: (1.0 + alpha * a) / a0,
            b1: (-2.0 * cos) / a0,
            b2: (1.0 - alpha * a) / a0,
            a1: (-2.0 * cos) / a0,
            a2: (1.0 - alpha / a) / a0,
        }
    }

    fn pass() -> Self {
        Self {
            b0: 1.0,
            ..Self::default()
        }
    }

    /// Moves `share` of the way to `target`. Between two stable filters every step is stable
    /// too: the stable (a1, a2) form a convex triangle.
    fn towards(&mut self, target: &Self, share: f64) {
        self.b0 += (target.b0 - self.b0) * share;
        self.b1 += (target.b1 - self.b1) * share;
        self.b2 += (target.b2 - self.b2) * share;
        self.a1 += (target.a1 - self.a1) * share;
        self.a2 += (target.a2 - self.a2) * share;
    }
}

/// One biquad's state (transposed direct form II).
#[derive(Clone, Copy, Debug, Default)]
struct State {
    z1: f64,
    z2: f64,
}

impl State {
    fn process(&mut self, c: &Coefficients, x: f64) -> f64 {
        let y = c.b0 * x + self.z1;
        self.z1 = c.b1 * x - c.a1 * y + self.z2;
        self.z2 = c.b2 * x - c.a2 * y;
        y
    }

    /// Clears state too small to hear.
    fn flush(&mut self, tiny: f64) {
        if self.z1.abs() < tiny {
            self.z1 = 0.0;
        }
        if self.z2.abs() < tiny {
            self.z2 = 0.0;
        }
    }
}

/// How long a change takes to glide in: about 10 ms, so a switch or a preset never clicks.
const RAMP_PER_SECOND: u32 = 100;
/// Filter state smaller than this is zero, so silence never runs on subnormal numbers.
const TINY: f64 = 1e-20;

/// The equalizer of one output, run on its real-time thread.
pub struct EqRun {
    shared: Arc<EqShared>,
    rate: u32,
    channels: usize,
    /// The version last taken from `shared`.
    seen: Option<u64>,
    /// The music passes untouched: off or flat, and no change gliding in.
    flat: bool,
    preamp: f64,
    coefficients: [Coefficients; BANDS],
    /// Where a change glides to, over `ramp_left` more frames.
    target_preamp: f64,
    target: [Coefficients; BANDS],
    ramp_left: u32,
    /// `channels × BANDS` states, made here so the real-time thread never allocates.
    states: Vec<State>,
}

impl EqRun {
    /// Filters for `channels` channels at `rate`, following `shared`. Made off the real-time
    /// thread.
    pub fn new(shared: Arc<EqShared>, rate: u32, channels: usize) -> Self {
        Self {
            shared,
            rate,
            channels: channels.max(1),
            seen: None,
            flat: true,
            preamp: 1.0,
            coefficients: [Coefficients::pass(); BANDS],
            target_preamp: 1.0,
            target: [Coefficients::pass(); BANDS],
            ramp_left: 0,
            states: vec![State::default(); channels.max(1) * BANDS],
        }
    }

    /// Takes a change of the settings, if there was one, to glide to. Off or flat glides to
    /// the pass-through filters, whose state is zero, and then passes the music untouched.
    fn refresh(&mut self) {
        let version = self.shared.version();
        if self.seen == Some(version) {
            return;
        }
        self.seen = Some(version);
        let params = self.shared.get();
        if params.is_flat() {
            self.target = [Coefficients::pass(); BANDS];
            self.target_preamp = 1.0;
        } else {
            self.target_preamp = 10f64.powf(f64::from(params.preamp_db) / 20.0);
            for ((target, hz), db) in self.target.iter_mut().zip(BANDS_HZ).zip(params.bands_db) {
                *target = Coefficients::peaking(hz, db, self.rate);
            }
        }
        if self.flat && params.is_flat() {
            return;
        }
        self.flat = false;
        self.ramp_left = (self.rate / RAMP_PER_SECOND).max(1);
    }

    /// Whether the music passes untouched now. Takes a change first, and once a buffer clears
    /// tiny filter state.
    pub fn is_flat(&mut self) -> bool {
        self.refresh();
        if !self.flat {
            for state in &mut self.states {
                state.flush(TINY);
            }
        }
        self.flat
    }

    /// Forgets what the filters heard: after a seek, the audio before it must not ring on.
    pub fn reset(&mut self) {
        self.states.fill(State::default());
    }

    /// One frame's step of a change gliding in.
    fn glide(&mut self) {
        if self.ramp_left == 0 {
            return;
        }
        let share = 1.0 / f64::from(self.ramp_left);
        self.preamp += (self.target_preamp - self.preamp) * share;
        for (now, target) in self.coefficients.iter_mut().zip(&self.target) {
            now.towards(target, share);
        }
        self.ramp_left -= 1;
        if self.ramp_left == 0 {
            self.coefficients = self.target;
            self.preamp = self.target_preamp;
            if self.preamp == 1.0 && self.target.iter().all(|c| *c == Coefficients::pass()) {
                self.flat = true;
                self.reset();
            }
        }
    }

    /// Runs one interleaved frame through the filters, in place.
    pub fn process_frame(&mut self, frame: &mut [f32]) {
        if self.flat {
            return;
        }
        self.glide();
        for (channel, sample) in frame.iter_mut().enumerate().take(self.channels) {
            let mut x = f64::from(*sample) * self.preamp;
            let states = &mut self.states[channel * BANDS..(channel + 1) * BANDS];
            for (state, coefficients) in states.iter_mut().zip(&self.coefficients) {
                x = state.process(coefficients, x);
            }
            if x.is_finite() && x.abs() < 16.0 {
                *sample = x as f32;
            } else {
                // A broken sample must not leave the channel's filters broken too.
                states.fill(State::default());
                *sample = 0.0;
            }
        }
    }

    /// Runs interleaved `samples` through the filters, in place. Takes a change first.
    pub fn process(&mut self, samples: &mut [f32]) {
        if self.is_flat() {
            return;
        }
        let channels = self.channels;
        for frame in samples.chunks_exact_mut(channels) {
            self.process_frame(frame);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 48_000;

    /// A sine of `hz` at amplitude 0.25, `frames` long, on `channels` channels.
    fn sine(hz: f32, frames: usize, channels: usize) -> Vec<f32> {
        (0..frames)
            .flat_map(|n| {
                let value = 0.25 * (std::f32::consts::TAU * hz * n as f32 / RATE as f32).sin();
                std::iter::repeat_n(value, channels)
            })
            .collect()
    }

    /// The RMS of channel 0 over the second half (after the filters settle).
    fn rms(samples: &[f32], channels: usize) -> f32 {
        let frames: Vec<f32> = samples.iter().step_by(channels).copied().collect();
        let tail = &frames[frames.len() / 2..];
        (tail.iter().map(|s| s * s).sum::<f32>() / tail.len() as f32).sqrt()
    }

    fn run(params: EqParams, input: &[f32], channels: usize) -> Vec<f32> {
        let shared = EqShared::new();
        shared.set(params);
        let mut eq = EqRun::new(shared, RATE, channels);
        let mut out = input.to_vec();
        eq.process(&mut out);
        out
    }

    fn band(index: usize, db: f32) -> EqParams {
        let mut bands_db = [0.0; BANDS];
        bands_db[index] = db;
        EqParams {
            on: true,
            bands_db,
            preamp_db: 0.0,
        }
    }

    fn db(ratio: f32) -> f32 {
        20.0 * ratio.log10()
    }

    #[test]
    fn off_or_flat_leaves_the_music_bit_for_bit() {
        let input = sine(1_000.0, 4_800, 2);
        assert_eq!(run(EqParams::default(), &input, 2), input);
        let flat_on = EqParams {
            on: true,
            ..EqParams::default()
        };
        assert_eq!(run(flat_on, &input, 2), input);
        let off_with_bands = EqParams {
            on: false,
            ..band(5, 6.0)
        };
        assert_eq!(run(off_with_bands, &input, 2), input);
    }

    #[test]
    fn a_band_lifts_its_own_frequency_by_its_gain() {
        let input = sine(1_000.0, 48_000, 1);
        let before = rms(&input, 1);
        let boosted = rms(&run(band(5, 6.0), &input, 1), 1);
        assert!(
            (db(boosted / before) - 6.0).abs() < 0.3,
            "{}",
            db(boosted / before)
        );
        let cut = rms(&run(band(5, -6.0), &input, 1), 1);
        assert!((db(cut / before) + 6.0).abs() < 0.3, "{}", db(cut / before));
    }

    #[test]
    fn a_band_leaves_far_frequencies_nearly_alone() {
        let input = sine(8_000.0, 48_000, 1);
        let before = rms(&input, 1);
        let after = rms(&run(band(1, 12.0), &input, 1), 1);
        assert!(db(after / before).abs() < 0.5, "{}", db(after / before));
    }

    #[test]
    fn the_preamp_scales_everything() {
        let input = sine(440.0, 9_600, 2);
        let params = EqParams {
            on: true,
            bands_db: [0.0; BANDS],
            preamp_db: -6.0,
        };
        let out = run(params, &input, 2);
        let ratio = rms(&out, 2) / rms(&input, 2);
        assert!((db(ratio) + 6.0).abs() < 0.05, "{}", db(ratio));
    }

    #[test]
    fn channels_are_filtered_apart() {
        // Left a 1 kHz sine, right silence: the right stays silent.
        let mut input = sine(1_000.0, 4_800, 2);
        for frame in input.as_chunks_mut::<2>().0 {
            frame[1] = 0.0;
        }
        let out = run(band(5, 12.0), &input, 2);
        assert!(out.as_chunks::<2>().0.iter().all(|frame| frame[1] == 0.0));
    }

    #[test]
    fn a_change_is_taken_at_the_next_buffer() {
        let shared = EqShared::new();
        let mut eq = EqRun::new(Arc::clone(&shared), RATE, 1);
        let input = sine(1_000.0, 4_800, 1);
        let mut out = input.clone();
        eq.process(&mut out);
        assert_eq!(out, input, "flat at first");
        shared.set(band(5, 12.0));
        let mut out = input.clone();
        eq.process(&mut out);
        assert_ne!(out, input);
    }

    #[test]
    fn odd_values_are_clamped_and_never_poison_the_music() {
        let mut params = band(0, f32::NAN);
        params.bands_db[1] = 99.0;
        params.preamp_db = f32::INFINITY;
        let clamped = params.clamped();
        assert_eq!(clamped.bands_db[0], 0.0);
        assert_eq!(clamped.bands_db[1], MAX_DB);
        assert_eq!(clamped.preamp_db, 0.0);
        let out = run(params, &sine(62.0, 9_600, 1), 1);
        assert!(out.iter().all(|s| s.is_finite()));
    }

    /// The largest jump between two samples in a row.
    fn largest_step(samples: &[f32]) -> f32 {
        samples
            .windows(2)
            .map(|pair| (pair[1] - pair[0]).abs())
            .fold(0.0, f32::max)
    }

    #[test]
    fn switching_on_and_off_glides_and_then_is_bit_for_bit_again() {
        let shared = EqShared::new();
        let mut eq = EqRun::new(Arc::clone(&shared), RATE, 1);
        // A steady level: a click shows as a jump between samples.
        let input = vec![0.5_f32; 4_800];
        let mut out = input.clone();
        eq.process(&mut out);
        assert_eq!(out, input);
        shared.set(EqParams {
            on: true,
            bands_db: [0.0; BANDS],
            preamp_db: -6.0,
        });
        let mut out = input.clone();
        eq.process(&mut out);
        assert!(largest_step(&out) < 0.01, "on: {}", largest_step(&out));
        assert!((out[4_799] - 0.25).abs() < 0.01, "{}", out[4_799]);
        shared.set(EqParams::default());
        let mut out = input.clone();
        eq.process(&mut out);
        assert!(largest_step(&out) < 0.01, "off: {}", largest_step(&out));
        let mut out = input.clone();
        eq.process(&mut out);
        assert_eq!(out, input, "after the glide, untouched");
    }

    #[test]
    fn a_broken_sample_does_not_silence_the_channel() {
        let shared = EqShared::new();
        shared.set(band(1, 6.0));
        let mut eq = EqRun::new(shared, RATE, 1);
        let mut samples = sine(62.0, 4_800, 1);
        samples[100] = f32::NAN;
        eq.process(&mut samples);
        assert_eq!(samples[100], 0.0);
        assert!(
            samples[4_000..].iter().any(|s| s.abs() > 0.1),
            "the channel came back"
        );
    }

    #[test]
    fn silence_leaves_no_tiny_state() {
        let shared = EqShared::new();
        shared.set(band(0, 12.0));
        let mut eq = EqRun::new(shared, RATE, 1);
        let mut tone = sine(31.0, 4_800, 1);
        eq.process(&mut tone);
        for _ in 0..200 {
            let mut silence = vec![0.0_f32; 4_800];
            eq.process(&mut silence);
        }
        eq.is_flat();
        assert!(
            eq.states
                .iter()
                .all(|s| (s.z1 == 0.0 || s.z1.abs() >= TINY) && (s.z2 == 0.0 || s.z2.abs() >= TINY)),
            "subnormal state left"
        );
    }

    #[test]
    fn a_band_above_half_the_rate_passes() {
        let c = Coefficients::peaking(16_000.0, 12.0, 22_050);
        assert_eq!(c, Coefficients::pass());
    }
}
