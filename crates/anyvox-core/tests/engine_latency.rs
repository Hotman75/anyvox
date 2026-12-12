//! J1-15: the measured latency matches the delay injected by the service,
//! within 50 ms.

mod engine_support;

use std::time::Duration;

use anyvox_core::api::command::EngineCommand;
use anyvox_core::api::event::EngineEvent;
use anyvox_core::audio::format::{BLOCK_SAMPLES, INTERNAL_SAMPLE_RATE, duration_of};
use anyvox_core::config::direction::Direction;
use anyvox_core::ports::clock::Timestamp;
use anyvox_core::ports::translation::SessionEvent;
use anyvox_testkit::onset::first_onset;
use anyvox_testkit::signals;
use engine_support::{Harness, tone};

const RATE: u32 = INTERNAL_SAMPLE_RATE;
const TOLERANCE: Duration = Duration::from_millis(50);
/// Error allowed on the start of speech: half a block.
const ONSET_TOLERANCE: Duration = Duration::from_millis(5);
/// Level taken as the true start of speech (−50 dBFS, the detector's gate).
const ONSET_LEVEL: f32 = 0.003;

/// One measurement and what it should have been.
struct Measure {
    /// Latency the engine reported.
    measured: Duration,
    /// From the true start of speech to the step that wrote the first
    /// translated block.
    actual: Duration,
}

/// Speaks a steady tone after one second of quiet; the service answers
/// `delay` after the first sample of speech reached the microphone.
fn measure(delay: Duration) -> Duration {
    let speech = signals::sine(RATE, 300.0, 0.3, Duration::from_secs(1));
    measure_with(&speech, delay, 1).measured
}

/// Like [`measure`] with `speech`, whose first sample louder than
/// `ONSET_LEVEL` is its true start, wherever it falls in a block. The
/// microphone hands its blocks over `burst` at a time, the first ones late.
fn measure_with(speech: &[f32], delay: Duration, burst: usize) -> Measure {
    let mut h = Harness::new();
    h.command(EngineCommand::SetTranslationEnabled(true));
    let quiet = signals::silence(RATE, Duration::from_secs(1));
    let after = signals::silence(RATE, delay + Duration::from_secs(1));
    let signal = signals::concat(&[&quiet, speech, &after]);

    let first = quiet.len() + first_onset(speech, ONSET_LEVEL).expect("speech is loud");
    let onset_block = first / BLOCK_SAMPLES;
    let within_block = duration_of(RATE, first % BLOCK_SAMPLES);
    let mut onset: Option<Timestamp> = None;
    let mut answered = false;
    let mut written_at = None;
    for (index, block) in signal.chunks(BLOCK_SAMPLES).enumerate() {
        if let Some(onset) = onset
            && !answered
            && h.now() >= onset + delay
        {
            let session = h.service.last().expect("opened on speech");
            session.emit(SessionEvent::Audio(tone(0.5, Duration::from_millis(300))));
            answered = true;
        }
        if index == onset_block {
            // The block pushed at this step spans the 10 ms before the
            // clock's next reading.
            onset = Some(h.now() + within_block);
        }
        h.step_late(block, burst);
        if written_at.is_none() && !latencies(&h).is_empty() {
            written_at = Some(h.now());
        }
    }
    assert!(answered);
    let measured = latencies(&h);
    assert_eq!(measured.len(), 1, "{measured:?}");
    assert_eq!(h.snapshot().outbound.last_latency, Some(measured[0]));
    assert_eq!(h.snapshot().outbound.median_latency, Some(measured[0]));
    let onset = onset.expect("speech pushed");
    Measure {
        measured: measured[0],
        actual: written_at
            .expect("measured")
            .saturating_duration_since(onset),
    }
}

fn latencies(h: &Harness) -> Vec<Duration> {
    h.events
        .iter()
        .filter_map(|e| match e {
            EngineEvent::LatencyMeasured {
                direction: Direction::Outbound,
                latency,
            } => Some(*latency),
            _ => None,
        })
        .collect()
}

#[test]
fn measured_latency_matches_the_injected_delay() {
    for ms in [300, 500, 1_500, 2_500] {
        let injected = Duration::from_millis(ms);
        let measured = measure(injected);
        let error = measured.abs_diff(injected);
        assert!(
            error <= TOLERANCE,
            "injected {injected:?}, measured {measured:?}"
        );
    }
}

/// The measurement starts at the estimated start of speech, not at the
/// block that confirmed it: for a steady tone and for speech that fades in
/// like a voice, it matches the true delay to within half a block.
#[test]
fn latency_counts_from_the_start_of_speech() {
    let mut inputs = vec![(
        "tone".to_owned(),
        signals::sine(RATE, 300.0, 0.3, Duration::from_secs(1)),
    )];
    for seed in 1..=4 {
        inputs.push((
            format!("speech {seed}"),
            signals::speech_like(RATE, Duration::from_millis(1_500), seed),
        ));
    }
    for (name, speech) in inputs {
        for ms in [400, 1_800] {
            let m = measure_with(&speech, Duration::from_millis(ms), 1);
            assert!(
                m.measured.abs_diff(m.actual) <= ONSET_TOLERANCE,
                "{name}: measured {:?}, actual {:?}",
                m.measured,
                m.actual
            );
        }
    }
}

/// Blocks handed over four or five at a time (the first ones late) are
/// dated from when they were captured, not when they were read: the
/// measurement is off by exactly as much as with blocks handed over one by
/// one (the start of speech within its block).
#[test]
fn late_blocks_are_dated_from_their_capture() {
    let speech = signals::speech_like(RATE, Duration::from_millis(1_500), 7);
    let error = |m: &Measure| m.measured.as_secs_f64() - m.actual.as_secs_f64();
    for ms in [400, 1_800] {
        let delay = Duration::from_millis(ms);
        let on_time = error(&measure_with(&speech, delay, 1));
        assert!(on_time.abs() <= ONSET_TOLERANCE.as_secs_f64() * 2.0);
        for burst in [4, 5] {
            let late = error(&measure_with(&speech, delay, burst));
            assert!(
                (late - on_time).abs() < 1e-6,
                "bursts of {burst}: off by {late} s, {on_time} s on time"
            );
        }
    }
}
