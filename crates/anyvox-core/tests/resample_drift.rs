//! J1-4: resampling keeps a 1 kHz sine within ±0.5 dB; drift of ±0.1 %
//! over 10 virtual minutes causes neither overflow nor underrun.

use std::time::Duration;

use anyvox_core::audio::convert::{f32_to_pcm16, pcm16_to_f32};
use anyvox_core::audio::drift::{DriftCompensator, DriftConfig, MAX_OUTPUT_SAMPLES};
use anyvox_core::audio::format::{
    BLOCK_SAMPLES, DOWNLINK_SAMPLE_RATE, INTERNAL_SAMPLE_RATE, UPLINK_SAMPLE_RATE,
};
use anyvox_core::audio::resample::{Decimator, Interpolator};
use anyvox_core::ports::sink::AudioSink;
use anyvox_testkit::assert_audio::rms;
use anyvox_testkit::fake_sink::{FakeSink, Recording};
use anyvox_testkit::signals;

const AMPLITUDE: f32 = 0.5;

fn gain_db(samples: &[f32]) -> f32 {
    20.0 * (rms(samples) / (AMPLITUDE / 2.0_f32.sqrt())).log10()
}

#[test]
fn uplink_keeps_1_khz_sine_within_half_a_db() {
    let input = signals::sine(
        INTERNAL_SAMPLE_RATE,
        1_000.0,
        AMPLITUDE,
        Duration::from_secs(2),
    );
    let mut decimator = Decimator::uplink();
    let mut resampled = vec![0.0; decimator.max_output(input.len())];
    let n = decimator.process(&input, &mut resampled);
    // Through PCM16, as sent to the session.
    let mut pcm = vec![0_i16; n];
    f32_to_pcm16(&resampled[..n], &mut pcm);
    let mut back = vec![0.0; n];
    pcm16_to_f32(&pcm, &mut back);
    assert_eq!(n, 2 * UPLINK_SAMPLE_RATE as usize);
    let gain = gain_db(&back[1_000..]);
    assert!(gain.abs() <= 0.5, "uplink gain {gain} dB");
}

#[test]
fn downlink_keeps_1_khz_sine_within_half_a_db() {
    let input = signals::sine(
        DOWNLINK_SAMPLE_RATE,
        1_000.0,
        AMPLITUDE,
        Duration::from_secs(2),
    );
    let mut pcm = vec![0_i16; input.len()];
    f32_to_pcm16(&input, &mut pcm);
    let mut float = vec![0.0; pcm.len()];
    pcm16_to_f32(&pcm, &mut float);
    let mut interpolator = Interpolator::downlink();
    let mut output = vec![0.0; interpolator.output_len(float.len())];
    assert_eq!(interpolator.process(&float, &mut output), 96_000);
    let gain = gain_db(&output[1_000..]);
    assert!(gain.abs() <= 0.5, "downlink gain {gain} dB");
}

/// Source on one clock (rate × (1 + `drift`)), sink on another, 10 virtual
/// minutes in 10 ms steps. Returns (dropped, inserted) samples.
fn run_drift(drift: f64, signal: &[f32]) -> (u64, u64) {
    let config = DriftConfig::default();
    let capacity = 9_600; // 200 ms, as the playback ring of the adapters.
    let (mut sink, handle) = FakeSink::with_recording(capacity, Recording::CountersOnly);
    let mut compensator = DriftCompensator::new(config);
    let mut output = [0.0; MAX_OUTPUT_SAMPLES];
    let produced_per_step = BLOCK_SAMPLES as f64 * (1.0 + drift);
    let mut source_backlog = 0.0_f64;
    let mut position = 0;
    let mut playing = false;
    let steps = 60_000; // 600 s

    for step in 0..steps {
        source_backlog += produced_per_step;
        while source_backlog >= BLOCK_SAMPLES as f64 {
            source_backlog -= BLOCK_SAMPLES as f64;
            let block: [f32; BLOCK_SAMPLES] =
                std::array::from_fn(|i| signal[(position + i) % signal.len()]);
            position += BLOCK_SAMPLES;
            let (len, _) = compensator.process(&block, sink.fill().queued, &mut output);
            let accepted = sink.write(&output[..len]);
            assert_eq!(accepted, len, "sink overflow at step {step}");
        }
        if !playing && sink.fill().queued >= config.target {
            playing = true;
        }
        if playing {
            handle.play(BLOCK_SAMPLES);
        }
    }
    assert!(
        handle.gaps().is_empty(),
        "underruns: {:?}",
        handle.longest_gap()
    );
    let queued = sink.fill().queued as i64;
    let distance = (queued - config.target as i64).abs();
    assert!(
        distance <= (config.hard_limit + 2 * BLOCK_SAMPLES) as i64,
        "fill {queued} far from target {}",
        config.target
    );
    (compensator.dropped(), compensator.inserted())
}

#[test]
fn drift_of_plus_0_1_percent_over_10_minutes_does_not_overflow() {
    let speech = signals::speech_like(INTERNAL_SAMPLE_RATE, Duration::from_secs(10), 7);
    let (dropped, inserted) = run_drift(0.001, &speech);
    // 0.1 % of 10 minutes at 48 kHz is 28,800 samples, give or take what
    // the sink holds (dead band and start-up).
    let net = dropped as i64 - inserted as i64;
    assert!((net - 28_800).abs() <= 1_500, "net dropped {net}");
}

#[test]
fn drift_of_minus_0_1_percent_over_10_minutes_does_not_run_dry() {
    let speech = signals::speech_like(INTERNAL_SAMPLE_RATE, Duration::from_secs(10), 11);
    let (dropped, inserted) = run_drift(-0.001, &speech);
    let net = inserted as i64 - dropped as i64;
    assert!((net - 28_800).abs() <= 1_500, "net inserted {net}");
}

#[test]
fn drift_is_held_even_without_any_pause() {
    let tone = signals::sine(
        INTERNAL_SAMPLE_RATE,
        1_000.0,
        AMPLITUDE,
        Duration::from_secs(1),
    );
    run_drift(0.001, &tone);
    run_drift(-0.001, &tone);
}
