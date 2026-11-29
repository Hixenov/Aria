//! What the music sounds like right now, for the visualizer (since 0.5.2).
//!
//! The music's input writes every frame it plays into [`Scope`], mixed to mono, after the
//! equalizer and before the volume; the UI reads the latest samples whenever it draws and turns
//! them into bars with [`spectrum`]. The writer never waits and never allocates; a reader may
//! see a frame or two torn while it is being written, which a picture never shows.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

/// How many of the latest samples are kept.
pub const SCOPE_LEN: usize = 2048;

/// The latest music samples, shared between an output's real-time thread and the UI.
#[derive(Debug)]
pub struct Scope {
    samples: Box<[AtomicU32]>,
    /// How many samples have been written, ever.
    written: AtomicU64,
    /// The rate they are at.
    rate: AtomicU32,
}

impl Scope {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            samples: (0..SCOPE_LEN).map(|_| AtomicU32::new(0)).collect(),
            written: AtomicU64::new(0),
            rate: AtomicU32::new(0),
        })
    }

    /// The rate the samples are at, set by the output that writes them.
    pub fn set_rate(&self, rate: u32) {
        self.rate.store(rate, Ordering::Relaxed);
    }

    pub fn rate(&self) -> u32 {
        self.rate.load(Ordering::Relaxed)
    }

    /// Adds one interleaved frame, mixed to mono. Real-time safe.
    pub fn push_frame(&self, frame: &[f32]) {
        if frame.is_empty() {
            return;
        }
        let sum: f32 = frame.iter().sum();
        let mono = sum / frame.len() as f32;
        let mono = if mono.is_finite() { mono } else { 0.0 };
        let at = self.written.load(Ordering::Relaxed);
        let slot = (at % SCOPE_LEN as u64) as usize;
        self.samples[slot].store(mono.to_bits(), Ordering::Relaxed);
        self.written.store(at.wrapping_add(1), Ordering::Release);
    }

    /// Fills `out` with the latest `out.len()` samples (at most [`SCOPE_LEN`]), oldest first,
    /// and returns how many have been written ever, so a reader can tell when nothing new came.
    pub fn latest(&self, out: &mut [f32]) -> u64 {
        let written = self.written.load(Ordering::Acquire);
        let len = out.len().min(SCOPE_LEN);
        let start = written.saturating_sub(len as u64);
        for (index, sample) in out.iter_mut().enumerate() {
            let at = start + index as u64;
            *sample = if index < len && at < written {
                f32::from_bits(
                    self.samples[(at % SCOPE_LEN as u64) as usize].load(Ordering::Relaxed),
                )
            } else {
                0.0
            };
        }
        written
    }
}

/// The lowest and highest bar's frequencies, in hertz.
pub const SPECTRUM_HZ: (f32, f32) = (40.0, 16_000.0);
/// The quietest level a bar shows, in decibels below full scale.
pub const FLOOR_DB: f32 = -60.0;

/// `bars` levels from 0 (silent) to 1 (full scale) for `samples` at `rate`: one band each,
/// spaced evenly in pitch between [`SPECTRUM_HZ`], each the loudest frequency in its band,
/// measured through a Hann window. Only the first power-of-two samples are used.
pub fn spectrum(samples: &[f32], rate: u32, bars: usize) -> Vec<f32> {
    let mut out = vec![0.0; bars];
    let n = if samples.len() < 2 {
        0
    } else {
        1 << samples.len().ilog2()
    };
    if n < 2 || rate == 0 || bars == 0 {
        return out;
    }
    let nyquist = rate as f32 / 2.0;
    let (low, high) = SPECTRUM_HZ;
    let high = high.min(nyquist * 0.95);
    if high <= low {
        return out;
    }
    let window = |i: usize| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / (n - 1) as f32).cos();
    let mut re: Vec<f32> = samples[..n]
        .iter()
        .enumerate()
        .map(|(i, sample)| sample * window(i))
        .collect();
    let mut im = vec![0.0_f32; n];
    fft(&mut re, &mut im);
    // A full-scale sine through the window peaks at this, which is 0 dB.
    let full = (0..n).map(window).sum::<f32>() / 2.0;
    let bin_hz = rate as f32 / n as f32;
    let edge = |at: f32| low * (high / low).powf(at);
    for (bar, level) in out.iter_mut().enumerate() {
        let from = edge(bar as f32 / bars as f32);
        let to = edge((bar + 1) as f32 / bars as f32);
        // At least the nearest bin, so narrow low bands still read something.
        // Never the DC bin: an offset in a file must not light the lowest bar.
        let first = ((from / bin_hz).floor() as usize).max(1);
        let last = ((to / bin_hz).ceil() as usize).max(first + 1).min(n / 2);
        let peak = (first..last)
            .map(|bin| (re[bin] * re[bin] + im[bin] * im[bin]).sqrt())
            .fold(0.0_f32, f32::max);
        let db = 20.0 * (peak / full).max(1e-9).log10();
        *level = ((db - FLOOR_DB) / -FLOOR_DB).clamp(0.0, 1.0);
    }
    out
}

/// An in-place radix-2 FFT of `re` + i·`im`, whose length is a power of two.
fn fft(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let angle = -std::f32::consts::TAU / len as f32;
        let (w_im, w_re) = angle.sin_cos();
        for start in (0..n).step_by(len) {
            let (mut c_re, mut c_im) = (1.0_f32, 0.0_f32);
            for k in 0..len / 2 {
                let (a, b) = (start + k, start + k + len / 2);
                let t_re = re[b] * c_re - im[b] * c_im;
                let t_im = re[b] * c_im + im[b] * c_re;
                re[b] = re[a] - t_re;
                im[b] = im[a] - t_im;
                re[a] += t_re;
                im[a] += t_im;
                let next = c_re * w_re - c_im * w_im;
                c_im = c_re * w_im + c_im * w_re;
                c_re = next;
            }
        }
        len <<= 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sine(hz: f32, rate: u32, n: usize, amplitude: f32) -> Vec<f32> {
        (0..n)
            .map(|i| amplitude * (std::f32::consts::TAU * hz * i as f32 / rate as f32).sin())
            .collect()
    }

    #[test]
    fn the_latest_samples_come_back_oldest_first() {
        let scope = Scope::new();
        let mut out = [9.0; 4];
        assert_eq!(scope.latest(&mut out), 0);
        assert_eq!(out, [0.0; 4], "nothing written yet");
        for value in 1..=6 {
            scope.push_frame(&[value as f32, value as f32]);
        }
        assert_eq!(scope.latest(&mut out), 6);
        assert_eq!(out, [3.0, 4.0, 5.0, 6.0]);
    }

    #[test]
    fn a_frame_is_mixed_to_mono_and_odd_values_are_silence() {
        let scope = Scope::new();
        scope.push_frame(&[1.0, 0.0]);
        scope.push_frame(&[f32::NAN, 1.0]);
        let mut out = [0.0; 2];
        scope.latest(&mut out);
        assert_eq!(out, [0.5, 0.0]);
    }

    #[test]
    fn the_ring_wraps_and_keeps_the_newest() {
        let scope = Scope::new();
        for value in 0..(SCOPE_LEN + 10) {
            scope.push_frame(&[value as f32]);
        }
        let mut out = vec![0.0; SCOPE_LEN];
        scope.latest(&mut out);
        assert_eq!(out[SCOPE_LEN - 1], (SCOPE_LEN + 9) as f32);
        assert_eq!(out[0], 10.0);
    }

    #[test]
    fn a_tone_lights_the_bar_nearest_its_pitch() {
        let rate = 48_000;
        let bars = spectrum(&sine(1_000.0, rate, 2048, 0.5), rate, 32);
        let loudest = bars
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(b.1))
            .map(|(index, _)| index)
            .unwrap();
        // The bar whose band holds 1 kHz.
        let (low, high) = SPECTRUM_HZ;
        let nearest = ((1_000.0_f32 / low).ln() / (high / low).ln() * 32.0) as usize;
        assert!(loudest.abs_diff(nearest) <= 1, "{loudest} vs {nearest}");
        // Half scale is about −6 dB: 0.9 of the way up from −60.
        assert!((bars[loudest] - 0.9).abs() < 0.08, "{}", bars[loudest]);
        assert!(bars[0] < 0.4, "a far bar stays low: {}", bars[0]);
    }

    #[test]
    fn silence_and_odd_input_give_empty_bars() {
        assert_eq!(spectrum(&[0.0; 1024], 44_100, 8), vec![0.0; 8]);
        assert_eq!(spectrum(&[], 44_100, 8), vec![0.0; 8]);
        assert_eq!(spectrum(&[0.5; 16], 0, 4), vec![0.0; 4]);
        assert!(spectrum(&[0.1; 64], 44_100, 0).is_empty());
    }
}
