//! How much faster than the music Aria decodes, resamples and equalizes it. Run by hand:
//!
//! ```text
//! cargo test --release -p aria-audio --test perf -- --ignored --nocapture
//! ```

use std::{
    path::Path,
    time::{Duration, Instant},
};

use aria_audio::{
    decode::TrackDecoder,
    eq::{EqParams, EqRun, EqShared},
    resample::Resampler,
};

/// The seconds of music in `rounds` plays of the fixture, and how long making them took, with
/// its rate changed to 96 kHz and a band of the equalizer raised.
fn play(name: &str, rounds: usize) -> (f64, Duration) {
    const TO: u32 = 96_000;
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name);
    let mut params = EqParams {
        on: true,
        ..EqParams::default()
    };
    params.bands_db[0] = 6.0;
    let shared = EqShared::new();
    shared.set(params);
    let (mut seconds, start) = (0.0, Instant::now());
    for _ in 0..rounds {
        let run = || -> Result<f64, aria_audio::AudioError> {
            let mut decoder = TrackDecoder::open(&path)?;
            let (rate, channels) = (decoder.info().sample_rate, decoder.info().channels);
            let mut resampler = Resampler::new(rate, TO, channels)?;
            let mut eq = EqRun::new(shared.clone(), TO, usize::from(channels));
            let (mut out, mut samples) = (Vec::new(), 0);
            while let Some(block) = decoder.next_block()? {
                samples += block.len();
                out.clear();
                resampler.process(block, &mut out)?;
                eq.process(&mut out);
                std::hint::black_box(&out);
            }
            Ok(samples as f64 / f64::from(channels) / f64::from(rate))
        };
        seconds += run().unwrap_or_else(|err| panic!("{name}: {err}"));
    }
    (seconds, start.elapsed())
}

#[test]
#[ignore = "timing run: cargo test --release -p aria-audio --test perf -- --ignored --nocapture"]
fn music_is_made_much_faster_than_it_plays() {
    for name in [
        "tone.flac",
        "noise.mp3",
        "noise.m4a",
        "noise.ogg",
        "noise.opus",
    ] {
        let (seconds, took) = play(name, 100);
        let share = took.as_secs_f64() / seconds * 100.0;
        println!("{name:10} {share:.2} % of one core while it plays");
        if !cfg!(debug_assertions) {
            assert!(share < 10.0, "{name}: {share} %");
        }
    }
}
