//! J1-15: the virtual microphone keeps its cadence whatever the
//! microphone does: a running microphone that delivers nothing, or blocks
//! delivered late in bursts.

mod engine_support;

use std::time::Duration;

use anyvox_core::api::command::EngineCommand;
use anyvox_core::audio::format::{BLOCK_SAMPLES, INTERNAL_SAMPLE_RATE};
use anyvox_core::ports::devices::DeviceId;
use anyvox_core::ports::translation::SessionEvent;
use anyvox_testkit::fake_session::OpenBehavior;
use anyvox_testkit::signals;
use engine_support::{Harness, MIC};

const RATE: u32 = INTERNAL_SAMPLE_RATE;

/// A microphone still running but delivering no block (a stalled driver)
/// does not starve the cable: blocks of silence keep it fed.
#[test]
fn stalled_microphone_keeps_the_cable_fed() {
    let mut h = Harness::new();
    let tone = signals::sine(RATE, 300.0, 0.3, Duration::from_secs(1));
    h.run(&tone);
    let cable = h.cable().expect("cable open");
    let before = cable.gaps().len();
    for _ in 0..30 {
        h.step(&[]);
    }
    h.run(&tone);
    assert_eq!(
        cable.gaps().len(),
        before,
        "cable ran dry: {:?}",
        cable.gaps()
    );
}

/// Blocks delivered five at a time, 50 ms late for the first: everything is
/// processed, in order, and the cable is neither starved nor fed faster than
/// it plays (it refuses nothing).
#[test]
fn bursts_from_the_microphone_are_caught_up() {
    let mut h = Harness::new();
    let tone = signals::sine(RATE, 300.0, 0.3, Duration::from_secs(1));
    h.run(&tone);
    let cable = h.cable().expect("cable open");
    let mic = h.devices.capture(&DeviceId::new(MIC)).expect("mic open");
    let before = cable.gaps().len();
    let written = cable.written_count();
    let steps = h.steps;
    for burst in tone.chunks(5 * BLOCK_SAMPLES) {
        for _ in 0..4 {
            h.step(&[]);
        }
        mic.push(burst);
        h.step(&[]);
    }
    assert_eq!(mic.pending(), 0, "every block read");
    let expected = (tone.len() as u64) - 4 * BLOCK_SAMPLES as u64;
    assert!(
        cable.written_count() - written >= expected,
        "{} samples written for {} pushed",
        cable.written_count() - written,
        tone.len()
    );
    let bound = (h.steps - steps + 1) * BLOCK_SAMPLES as u64;
    assert!(
        cable.written_count() - written <= bound,
        "{} samples written in {} steps",
        cable.written_count() - written,
        h.steps - steps
    );
    assert_eq!(cable.rejected_count(), 0, "cable overflowed");
    assert!(
        cable.gaps().len() - before <= 1,
        "cable ran dry: {:?}",
        cable.gaps()
    );
}

/// Audio sent to the service for `signal` spoken after a second of
/// silence, the microphone delivering its blocks `burst` at a time (the
/// first ones late).
fn sent_for(signal: &[f32], burst: usize) -> Vec<i16> {
    let mut h = Harness::new();
    h.command(EngineCommand::SetTranslationEnabled(true));
    let quiet = signals::silence(RATE, Duration::from_secs(1));
    h.run(&quiet);
    for block in signal.chunks(BLOCK_SAMPLES) {
        h.step_late(block, burst);
    }
    for _ in 0..300 {
        h.step(&[]);
    }
    h.service
        .sessions()
        .iter()
        .flat_map(|session| session.sent_samples())
        .collect()
}

/// A microphone delivering five blocks at a time, the first 40 ms late:
/// the silence standing in for it meanwhile feeds the cable only, so the
/// service receives exactly the microphone's audio, with no hole in the
/// middle of speech and nothing added.
#[test]
fn bursts_send_exactly_the_microphone_audio() {
    let speech = signals::speech_like(RATE, Duration::from_secs(3), 7);
    let steady = sent_for(&speech, 1);
    let bursty = sent_for(&speech, 5);
    assert!(!steady.is_empty(), "speech sent");
    assert_eq!(
        bursty.len(),
        steady.len(),
        "{} samples sent in bursts, {} steadily",
        bursty.len(),
        steady.len()
    );
    assert!(bursty == steady, "audio sent differs");
}

/// A running microphone that falls silent in the middle of speech for good
/// (a stalled driver reporting no error): after half a second its silence
/// counts as heard, so speech ends and the session's stream is ended.
#[test]
fn microphone_stalled_for_good_ends_the_speech() {
    let mut h = Harness::new();
    h.command(EngineCommand::SetTranslationEnabled(true));
    let speech = signals::speech_like(RATE, Duration::from_secs(1), 3);
    h.run(&speech);
    let session = h.service.last().expect("session opened");
    assert!(session.audio_stream_ends().is_empty(), "still speaking");
    // Half a second stalled, the speech release, then the tail of the
    // phrase (at most `first_audio_wait` while unanswered).
    for _ in 0..700 {
        h.step(&[]);
    }
    assert_eq!(session.audio_stream_ends().len(), 1, "stream ended");
}

/// A running microphone picking steady room noise (−40 dBFS) drops out
/// for 520 ms, past the half second its silence is waited for: the silence
/// then standing in for it does not lower the noise floor, so the noise
/// coming back is not taken for speech and no session is opened (billed).
#[test]
fn dropout_does_not_turn_room_noise_into_speech() {
    let mut h = Harness::new();
    h.command(EngineCommand::SetTranslationEnabled(true));
    let noise = signals::white_noise(RATE, 0.017, Duration::from_secs(2), 11);
    h.run(&noise);
    assert_eq!(h.service.opened(), 0, "steady noise is not speech");
    for _ in 0..52 {
        h.step(&[]);
    }
    let back = signals::white_noise(RATE, 0.017, Duration::from_secs(2), 12);
    h.run(&back);
    assert_eq!(
        h.service.opened(),
        0,
        "noise after the dropout taken for speech"
    );
}

/// A session that becomes ready while the microphone is late gets the
/// audio held for it at once: the silence standing in for the microphone
/// is not analysed, but the held audio keeps going out.
#[test]
fn held_audio_goes_out_while_the_microphone_is_late() {
    let mut h = Harness::new();
    h.service.set_open_behavior(OpenBehavior::Pending);
    h.command(EngineCommand::SetTranslationEnabled(true));
    h.run(&signals::speech_like(RATE, Duration::from_secs(1), 4));
    let session = h.service.last().expect("opened on speech");
    assert!(session.sent_chunks().is_empty(), "held until ready");
    h.step(&[]);
    session.emit(SessionEvent::Ready);
    for _ in 0..20 {
        h.step(&[]);
    }
    assert!(
        !session.sent_chunks().is_empty(),
        "held audio waited for the microphone"
    );
}
